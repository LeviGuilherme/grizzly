//! Texts made of values: `text.format(...)`, and the message of an `assert`.

use super::*;

/// The number a checked text is, or none when it is too large for the type.
pub(super) fn float(s: &str, ty: &Ty) -> Option<f64> {
    let v = match ty {
        Ty::Float(FloatTy::F32) => f64::from(s.parse::<f32>().ok()?),
        _ => s.parse::<f64>().ok()?,
    };
    v.is_finite().then_some(v)
}

impl<'a> Evaluator<'a> {
    pub(super) fn put(&mut self, bytes: &[u8]) {
        if let Some(sink) = self.sinks.last_mut() {
            sink.extend_from_slice(bytes);
        }
    }

    /// The text that `write` puts out. A `try` in one of its values may leave
    /// before the end.
    pub(super) fn written(&mut self, write: impl FnOnce(&mut Self) -> Eval<()>) -> Eval<Vec<u8>> {
        self.sinks.push(Vec::new());
        let done = write(self);
        let text = self.sinks.pop().unwrap_or_default();
        done.map(|()| text)
    }

    /// `text.format("...")`: the text, or the error when it does not fit.
    pub(super) fn format_into(
        &mut self,
        to: &'a TExpr,
        print: &'a TExpr,
        fail: &'a TExpr,
        span: Span,
    ) -> Eval<Value> {
        let TExprKind::Borrow(to) = &to.kind else {
            return self.unknown(span);
        };
        let sequence = match &to.ty {
            Ty::Struct(s) => {
                let info = &self.sigs.structs[s.0];
                info.sequence.map(|(d, c)| (d, c, &info.fields[d].ty))
            }
            _ => None,
        };
        let (d, c, room) = match sequence {
            Some((d, c, Ty::Array(_, n))) => (d, c, *n as usize),
            Some(_) => return self.cannot(span, "asks an allocator for memory"),
            None => return self.unknown(span),
        };
        let at = self.place(to)?;
        let text = self.written(|ev| ev.expr(print).map(|_| ()))?;
        if text.len() > room {
            return self.expr(fail);
        }
        self.work(room as u64 / 8, span)?;
        let used = text.len();
        let bytes = text.into_iter().chain(std::iter::repeat(0));
        let bytes = bytes.take(room).map(|b| Value::Int(i128::from(b)));
        self.write(&at.clone().then(d), Value::Parts(bytes.collect()), span)?;
        self.write(&at.then(c), Value::Int(used as i128), span)?;
        Ok(Value::Ok(Box::new(Value::Void)))
    }

    /// The pieces of a text, every value taken before the first is written.
    pub(super) fn write_parts(&mut self, parts: &'a [FmtPart], span: Span) -> Eval<()> {
        let mut vals = Vec::new();
        for p in parts {
            if let FmtPart::Value(e, _) = p {
                // A `show` is called at its place, on a copy taken now.
                vals.push(match &e.kind {
                    _ if e.ty != Ty::Void => self.expr(e)?,
                    TExprKind::Call(_, args) => match args.first().map(|a| &a.kind) {
                        Some(TExprKind::Borrow(v)) => self.expr(v)?,
                        _ => return self.unknown(span),
                    },
                    TExprKind::DynCall(_, _, recv, _) => self.expr(recv)?,
                    _ => return self.unknown(span),
                });
            }
        }
        let mut vals = vals.into_iter();
        for p in parts {
            match p {
                FmtPart::Text(t) => self.put(t),
                FmtPart::Value(e, form) => {
                    let v = vals.next().unwrap_or(Value::Void);
                    match (&e.kind, v) {
                        (_, v) if e.ty != Ty::Void => self.show(&e.ty, &v, *form, span)?,
                        (TExprKind::Call(f, args), v) => {
                            let at = Place::new(Base::Fixed(Rc::new(v)));
                            let mut all = vec![Value::Ref(Box::new(at))];
                            all.extend(self.all(&args[1..])?);
                            self.call(*f, all, e.span)?;
                        }
                        (TExprKind::DynCall(i, k, _, args), Value::Dyn(me)) => {
                            let args = self.all(args)?;
                            self.call_dyn(*i, *k, *me, args, e.span)?;
                        }
                        _ => return self.unknown(span),
                    }
                }
            }
        }
        Ok(())
    }

    /// A value as the language writes it.
    pub(super) fn show(&mut self, ty: &Ty, v: &Value, form: Form, span: Span) -> Eval<()> {
        let letter = |v: i128| u32::try_from(v).ok().and_then(char::from_u32);
        let text = match (form, ty, v) {
            (Form::Hex(n), _, Value::Int(v)) => {
                // As the 64 bits it is passed in.
                format!("{:0n$x}", *v as u64, n = usize::from(n))
            }
            (Form::Letter, Ty::Int(_), Value::Int(v)) => {
                let c = letter(*v).filter(char::is_ascii);
                c.unwrap_or('\u{FFFD}').to_string()
            }
            (_, Ty::Rune, Value::Int(v)) => letter(*v).unwrap_or('\u{FFFD}').to_string(),
            (_, _, Value::Int(v)) => v.to_string(),
            (_, _, Value::Bool(v)) => v.to_string(),
            (_, _, Value::Float(v)) => numbers::float(*v),
            (_, _, Value::Slice(s)) => {
                let bytes = self.bytes(s, span)?;
                self.put(&bytes);
                return Ok(());
            }
            (_, Ty::Enum(e), Value::Enum(i, data)) => {
                let info = &self.sigs.enums[e.0];
                let of = &info.variants[*i];
                self.put(format!("{}.{}", info.name, of.name).as_bytes());
                for (k, (f, v)) in of.fields.iter().zip(data).enumerate() {
                    self.put(if k == 0 { b"(" } else { b", " });
                    self.show(&f.ty, v, Form::Plain, span)?;
                }
                if data.is_empty() {
                    return Ok(());
                }
                ")".into()
            }
            _ => return self.unknown(span),
        };
        self.work(text.len() as u64 / 8, span)?;
        self.put(text.as_bytes());
        Ok(())
    }
}
