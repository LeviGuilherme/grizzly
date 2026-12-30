//! The questions of a round: what each one gives, or the error that says why
//! it gives nothing.

use super::*;
use crate::diag::Diagnostic;
use crate::sigs::{Answer, AskKey, ConstVal};
use crate::span::SourceMap;

/// How much a condition may take: with more, it stays in the program.
const CONDITION: u64 = 100_000;

/// An expression to run while compiling, as a function with no parameters.
#[derive(Debug, Clone)]
pub struct Question {
    pub key: AskKey,
    /// The constant it is the value of.
    pub of: Option<usize>,
    /// The condition of an `if`, or the value of a `switch`, which the program
    /// computes when the compiler cannot.
    pub condition: bool,
    pub body: TFn,
}

/// What is known of a question.
pub(super) enum State {
    Running,
    Done(Result<ConstVal, Stop>),
}

/// What the questions of a round give, for the next.
#[derive(Default)]
pub struct Answers {
    pub list: Vec<(AskKey, Answer)>,
    /// Whether another round has more to say with them.
    pub news: bool,
    /// The ones that nothing answers yet.
    pub open: Vec<Diagnostic>,
}

/// Computes the questions with the bodies of this round. `limit` is how many
/// steps each constant may take.
pub fn answer(
    sigs: &Sigs,
    fns: &[TFn],
    questions: &[Question],
    limit: u64,
    sources: &SourceMap,
) -> Answers {
    let mut out = Answers::default();
    if questions.is_empty() {
        return out;
    }
    let bodies = Bodies::with(fns, questions, limit);
    for (i, q) in questions.iter().enumerate() {
        match bodies.ask(sigs, i) {
            Ok(v) => {
                out.news = true;
                out.list.push((q.key.clone(), Ok(v)));
            }
            Err(s) if s.why == Why::Unknown => {
                if !q.condition {
                    out.open.push(unknown(sigs, q));
                }
            }
            Err(s) => {
                // A condition that is not known leaves this round as it is.
                out.news |= !q.condition;
                let d = Box::new(told(sigs, sources, (q, what(q)), &s, limit));
                out.list.push((q.key.clone(), Err(d)));
            }
        }
    }
    out
}

impl<'a> Bodies<'a> {
    pub(super) fn with(fns: &'a [TFn], questions: &'a [Question], limit: u64) -> Bodies<'a> {
        let mut out = Bodies::new(fns);
        out.questions = questions.iter().map(|q| Body::new(&q.body)).collect();
        out.limits = questions
            .iter()
            .map(|q| if q.condition { CONDITION } else { limit })
            .collect();
        let of = questions.iter().enumerate();
        out.waiting = of.filter_map(|(i, q)| Some((q.of?, i))).collect();
        out
    }

    /// What a question gives, computed once.
    pub(super) fn ask(&'a self, sigs: &'a Sigs, i: usize) -> Result<ConstVal, Stop> {
        let body = self.questions[i].get(sigs);
        let at = body.body.last().map_or(Span::default(), |s| match s {
            TStmt::Return(_, span) => *span,
            _ => Span::default(),
        });
        let stop = |why| Stop {
            why,
            at,
            what: String::new(),
        };
        match self.done.borrow().get(&i) {
            Some(State::Done(got)) => return got.clone(),
            Some(State::Running) => return Err(stop(Why::Cycle)),
            None => {}
        }
        self.done.borrow_mut().insert(i, State::Running);
        let mut ev = Evaluator::new(sigs, self, self.limits[i]);
        ev.enter(None, &body.locals, at);
        let ty = match body.body.last() {
            Some(TStmt::Return(Some(e), _)) => &e.ty,
            _ => &Ty::Error,
        };
        let got = ev.finish(&body.body).and_then(|flow| match flow {
            Flow::Return(v) => ev.kept(ty, &v, at),
            _ => ev.unknown(at),
        });
        let got = got.map_err(|x| match *x {
            Exit::Stop(s) => s,
            _ => stop(Why::Unknown),
        });
        self.done.borrow_mut().insert(i, State::Done(got.clone()));
        got
    }

    /// The value of a constant that waits for its answer. When it has none,
    /// its own error says why, unless it comes back to who asks.
    pub(super) fn waiting(&'a self, sigs: &'a Sigs, c: usize) -> Option<Result<ConstVal, Why>> {
        let i = *self.waiting.get(&c)?;
        let known = matches!(self.done.borrow().get(&i), Some(State::Done(_)));
        Some(self.ask(sigs, i).map_err(|s| match s.why {
            Why::Cycle if !known => {
                // The one that started the way around has the error.
                let mut done = self.done.borrow_mut();
                if let Some(State::Done(Err(s))) = done.get_mut(&i) {
                    s.why = Why::Unknown;
                }
                Why::Cycle
            }
            _ => Why::Unknown,
        }))
    }
}

impl<'a> Evaluator<'a> {
    /// The value as a constant keeps it.
    fn kept(&mut self, ty: &Ty, v: &Value, span: Span) -> Eval<ConstVal> {
        self.work(1, span)?;
        let refuse = |ev: &Self, what: &str| ev.stop(Why::Holds, span, what);
        if self.sigs.is_resource(ty) {
            return refuse(self, "a value that has to be released");
        }
        let sigs = self.sigs;
        let mut all = |tys: &mut dyn Iterator<Item = &Ty>, vals: &[Value]| {
            let of = tys.zip(vals);
            of.map(|(t, v)| self.kept(t, v, span))
                .collect::<Eval<Vec<ConstVal>>>()
        };
        Ok(match (v, ty) {
            (Value::Int(v), _) => ConstVal::Int(*v),
            (Value::Float(v), _) => ConstVal::Float(*v),
            (Value::Bool(v), _) => ConstVal::Bool(*v),
            (Value::Parts(vals), Ty::Struct(s)) => {
                let fields = &sigs.structs[s.0].fields;
                let vals = all(&mut fields.iter().map(|f| &f.ty), vals)?;
                match vals.iter().all(is_zero) {
                    true => ConstVal::Zero,
                    false => ConstVal::Struct(vals.into_iter().map(Some).collect()),
                }
            }
            (Value::Parts(vals), Ty::Array(t, _)) => {
                let vals = all(&mut std::iter::repeat(&**t), vals)?;
                match vals.iter().all(is_zero) {
                    true => ConstVal::Zero,
                    false => ConstVal::Array(vals),
                }
            }
            (Value::Slice(s), Ty::Slice(t, view)) => {
                if *view == View::Text {
                    return Ok(ConstVal::Str(self.bytes(s, span)?));
                }
                let vals = self.elements(s, span)?.to_vec();
                let vals = vals.iter().map(|v| self.kept(t, v, span));
                ConstVal::Slice(vals.collect::<Eval<_>>()?)
            }
            (Value::Enum(i, data), Ty::Enum(e)) => {
                let fields = &sigs.enums[e.0].variants[*i].fields;
                ConstVal::Enum(*i, all(&mut fields.iter().map(|f| &f.ty), data)?)
            }
            (Value::None, _) => ConstVal::None,
            (Value::Some(v), Ty::Opt(t)) => ConstVal::Some(Box::new(self.kept(t, v, span)?)),
            (Value::Ok(v), Ty::Res(t, _)) => match **v {
                Value::Void => ConstVal::Ok(None),
                _ => ConstVal::Ok(Some(Box::new(self.kept(t, v, span)?))),
            },
            (Value::Err(v), Ty::Res(_, e)) => ConstVal::Err(Box::new(self.kept(e, v, span)?)),
            (Value::Fn(id, None), _) => ConstVal::Fn(*id),
            (Value::Fn(..) | Value::Kept(..), _) => {
                return refuse(self, "a function with what it captured")
            }
            (Value::Ref(_) | Value::Dyn(_), _) => return refuse(self, "a reference"),
            _ => return self.unknown(span),
        })
    }
}

/// Whether a value is what `{}` gives.
fn is_zero(v: &ConstVal) -> bool {
    match v {
        ConstVal::Zero | ConstVal::None | ConstVal::Int(0) | ConstVal::Bool(false) => true,
        ConstVal::Float(v) => v.to_bits() == 0,
        _ => false,
    }
}

fn unknown(sigs: &Sigs, q: &Question) -> Diagnostic {
    match q.of {
        Some(c) => itself(sigs, c),
        None => Diagnostic::new(
            "E0201",
            q.key.0,
            "this value depends on itself, and cannot be computed",
        )
        .label("needed to know its own value"),
    }
}

fn itself(sigs: &Sigs, c: usize) -> Diagnostic {
    let info = &sigs.consts[c];
    let msg = format!("constant `{}` depends on its own value", info.name);
    Diagnostic::new("E0201", info.span, msg)
}

/// The text of the program at `span`, in one line, when it is short.
pub(super) fn written(sources: &SourceMap, span: Span) -> Option<String> {
    let text = &sources.file(span.file).text;
    let text = text.get(span.lo as usize..span.hi as usize)?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (text.chars().count() <= 40).then_some(text)
}

/// `fs.open` of `fs.open("limit.txt")`.
pub(super) fn callee(sources: &SourceMap, span: Span) -> Option<String> {
    let text = &sources.file(span.file).text;
    let text = text.get(span.lo as usize..span.hi as usize)?;
    let name = text.split('(').next()?;
    let name = name.strip_prefix("unsafe ").unwrap_or(name);
    let whole = text.ends_with(')') && name.len() < text.len();
    let of_names = |c: char| c.is_alphanumeric() || "_.<>, ".contains(c);
    (whole && !name.is_empty() && name.chars().all(of_names)).then(|| name.to_string())
}

/// What does `why` at `place`, for an error at `at`.
pub(super) fn reason(sources: &SourceMap, at: Span, place: Span, why: &str) -> String {
    let (line, _) = sources.line_col(place.file, place.lo);
    let on = match place.file == at.file {
        true => format!("line {line}"),
        false => format!("line {line} of {}", sources.file(place.file).display),
    };
    match (callee(sources, place), written(sources, place)) {
        (Some(f), _) => format!("it calls `{f}` on {on}, which {why}"),
        (None, Some(x)) => format!("it uses `{x}` on {on}, which {why}"),
        _ => format!("what is on {on} {why}"),
    }
}

/// What a question is, for a person.
fn what(q: &Question) -> &'static str {
    match q.of {
        Some(_) => "constant",
        None => "value",
    }
}

/// The error of a question that stopped.
pub(super) fn told(
    sigs: &Sigs,
    sources: &SourceMap,
    (q, what): (&Question, &str),
    s: &Stop,
    limit: u64,
) -> Diagnostic {
    let at = q.key.0;
    let file = &sources.file(s.at.file).display;
    let (line, _) = sources.line_col(s.at.file, s.at.lo);
    let expr = written(sources, at).map_or("it".into(), |e| format!("`{e}`"));
    let computed = |how: String| {
        Diagnostic::new(
            "E0902",
            at,
            format!("this {what} cannot be computed: {how}"),
        )
        .label("evaluated during compilation")
    };
    match &s.why {
        Why::Trap(kind) => {
            let d = computed(format!("{expr} ends in a trap"));
            d.note(match s.what.is_empty() {
                true => format!("{kind} at {file}:{line}"),
                false => format!("{kind} at {file}:{line}: {}", s.what),
            })
        }
        Why::Steps => computed(format!("{expr} takes more than {limit} steps"))
            .note(format!("it stopped at {file}:{line}"))
            .help("give `const_steps` a bigger number, under `[build]` in grizzly.toml"),
        Why::Deep => computed(format!("{expr} has too many calls inside one another"))
            .note(format!("{} at {file}:{line}", s.what)),
        Why::Cycle => match q.of {
            Some(c) => itself(sigs, c),
            None => unknown(sigs, q),
        },
        Why::Holds => Diagnostic::new("E0901", at, format!("this value cannot be a {what}"))
            .label(format!("holds {}", s.what))
            .help("a constant holds numbers, texts, structs, arrays, enums, optionals and errors"),
        Why::Cannot | Why::Unknown => {
            let msg = match callee(sources, at) {
                Some(f) => format!("`{f}` cannot run during compilation"),
                None => format!("this {what} cannot be computed during compilation"),
            };
            let d = Diagnostic::new("E0901", at, msg).label(format!("used to compute a {what}"));
            d.note(reason(sources, at, s.at, &s.what))
                .help("a constant can only depend on other constants")
        }
    }
}
