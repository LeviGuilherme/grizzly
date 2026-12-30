//! The contract of a function, `where` in its signature (Chapter 12).

use super::*;

/// The condition of a contract, with the variables it makes. The function has
/// them after its parameters, where no name reaches them.
pub(super) struct Clause {
    pub(super) cond: TExpr,
    params: usize,
    locals: Vec<Local>,
    dyn_uses: Vec<(Ty, usize)>,
    fn_uses: Vec<Ty>,
    hashed: Vec<Ty>,
}

impl Clause {
    pub(super) fn goes_with(&self, c: &mut Checker) {
        c.locals.extend_from_slice(&self.locals[self.params..]);
        c.dyn_uses.extend_from_slice(&self.dyn_uses);
        c.fn_uses.extend_from_slice(&self.fn_uses);
        c.hashed.extend_from_slice(&self.hashed);
    }

    /// The contract for the arguments of a call: a function that gives it.
    pub(super) fn with(&self, args: &[TExpr]) -> TFn {
        let mut f = TFn::giving(self.cond.clone(), self.locals.clone(), Vec::new());
        let args = args.iter().enumerate();
        let lets = args.map(|(i, a)| TStmt::Let(i, a.clone(), a.span));
        f.body = lets.chain(f.body).collect();
        f
    }
}

/// What a contract may not do, if it does. Whether what it calls may run is
/// asked when the bodies are known (`evaluate::contracts`).
fn wrong(c: &Checker, cond: &TExpr) -> Option<(Span, &'static str)> {
    let changes = |f: usize| {
        let mut params = c.sigs.fns[f].params.iter();
        params.any(|p| match p.mode {
            ParamMode::Ref => true,
            ParamMode::ConstRef => false,
            ParamMode::Value => c.sigs.changes_through(&p.ty),
        })
    };
    let mut found = None;
    each_part(cond, &mut |e| {
        let why = match &e.kind {
            TExprKind::Call(f, _) | TExprKind::CallSwap(f, _) if changes(*f) => {
                "a contract cannot change a value"
            }
            TExprKind::FormatInto(..) => "a contract cannot change a value",
            TExprKind::Try(_)
            | TExprKind::TryElse(..)
            | TExprKind::TryElseBlock(..)
            | TExprKind::OrElseBlock(..) => "a contract has no place for an error to go",
            TExprKind::Call(..) if c.sigs.is_resource(&e.ty) => {
                "a contract cannot make a value that has to be given back"
            }
            _ => return,
        };
        found.get_or_insert((e.span, why));
    });
    found
}

/// Checks the contract of a function.
pub(super) fn clause(
    sigs: &Sigs,
    sources: &SourceMap,
    (module, id): (usize, usize),
    f: &ast::FnDecl,
    env: &Env,
    found: &mut Found,
    diags: &mut Diags,
) -> Option<Clause> {
    let mut c = Checker::new(sigs, sources, &[], module, id);
    c.env = env.clone();
    let params = c.declare_params().len();
    let mut joined: Option<TExpr> = None;
    for cond in &f.contract {
        let t = c.expr(cond, Some(&Ty::Bool));
        if t.ty != Ty::Bool && !t.ty.is_error() {
            let msg = format!(
                "a contract is a condition, and this is `{}`",
                c.tyname(&t.ty)
            );
            c.diags
                .push(Diagnostic::new("E0201", cond.span, msg).label("not a `bool`"));
            break;
        }
        if let Some((at, why)) = wrong(&c, &t) {
            c.diags.push(
                Diagnostic::new("E0201", at, why)
                    .label("in a contract")
                    .help("a contract only looks at the parameters and constants"),
            );
            break;
        }
        joined = Some(match joined {
            None => t,
            Some(prev) => {
                let span = prev.span.to(t.span);
                let both = (Box::new(prev), Box::new(t));
                let kind = TExprKind::Binary(BinOp::And, both.0, both.1, ArithMode::Checked);
                texpr(kind, Ty::Bool, span)
            }
        });
    }
    c.report_literal_cuts();
    found.closures.extend(std::mem::take(&mut c.closures));
    found.questions.append(&mut c.questions);
    let good = c.diags.is_empty();
    diags.extend(c.diags);
    let cond = joined.filter(|_| good)?;
    Some(Clause {
        cond,
        params,
        locals: c.locals,
        dyn_uses: c.dyn_uses,
        fn_uses: c.fn_uses,
        hashed: c.hashed,
    })
}
