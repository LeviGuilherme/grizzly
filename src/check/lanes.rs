//! What a `Vector` and a number with a fraction have besides the functions of
//! `std.vector` (Chapter 30).

use super::*;

impl Checker<'_> {
    /// `v.sum()`, `a.dot(b)` and `a.mul_add(b, c)`, which the compiler writes
    /// itself: a trap has the line of the program, and `wrap` and `sat` serve
    /// them as they serve the operators.
    pub(super) fn lanes_call(
        &mut self,
        recv: &TExpr,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> Option<TExpr> {
        let ty = recv.ty.clone();
        let lanes = self.sigs.lanes_of(&ty);
        let elem = match (&lanes, &ty) {
            (Some((t, _)), _) => t.clone(),
            (None, Ty::Float(_)) => ty.clone(),
            _ => return None,
        };
        match name {
            "sum" | "dot" if lanes.is_none() => return None,
            "sum" | "dot" | "mul_add" => {}
            _ => return None,
        }
        if let Some(f) = self.sigs.method_of(&ty, name) {
            crate::names::record(nspan, crate::names::Def::Fn(f));
        }
        if name == "mul_add" && !matches!(elem, Ty::Float(_) | Ty::Param(..)) {
            let tn = self.tyname(&elem);
            self.diags.push(
                Diagnostic::new("E0207", nspan, format!("`{tn}` has no method `mul_add`"))
                    .label("only `f32` and `f64` have it")
                    .help("integers do not round: write `a * b + c`"),
            );
            self.args_only(args);
            return Some(error_expr(span));
        }
        let names: &[&str] = match name {
            "sum" => &[],
            "dot" => &["other"],
            _ => &["factor", "more"],
        };
        let params: Vec<ParamInfo> = names
            .iter()
            .map(|n| param(n, ty.clone(), ParamMode::Value))
            .collect();
        let Some(mut vals) = self.call_args(name, &params, None, args, span) else {
            return Some(error_expr(span));
        };
        vals.insert(0, recv.clone());
        let mode = self.mode;
        Some(match name {
            "mul_add" => texpr(TExprKind::Builtin(Builtin::MulAdd, vals), ty, span),
            "sum" => texpr(
                TExprKind::Builtin(Builtin::LanesSum(mode), vals),
                elem,
                span,
            ),
            _ => {
                let (b, a) = (vals.pop(), vals.pop());
                let (a, b) = (a.expect("the vector"), b.expect("one argument"));
                let kind = TExprKind::Binary(BinOp::Mul, Box::new(a), Box::new(b), mode);
                let product = texpr(kind, ty, span);
                let sum = TExprKind::Builtin(Builtin::LanesSum(mode), vec![product]);
                texpr(sum, elem, span)
            }
        })
    }

    /// `vector.dot(a, b)` is one name for three functions: the elements of the
    /// first slice say which.
    pub(super) fn dot_of(&mut self, f: usize, args: &[Expr]) -> usize {
        let m = self.sigs.fns[f].module;
        if self.sigs.modules[m].key != "std.vector" || self.sigs.fns[f].name != "dot" {
            return f;
        }
        let Some(first) = args.first() else { return f };
        // Its errors are told where the call is checked.
        let kept = std::mem::take(&mut self.diags);
        let ty = self.expr(first, None).ty;
        self.diags = kept;
        let elem = match &ty {
            Ty::Slice(t, _) | Ty::Array(t, _) => Some((**t).clone()),
            _ => self.seq_elem(&ty),
        };
        let other = match elem {
            Some(Ty::Int(IntTy::I8)) => "dot_i8",
            Some(Ty::Int(IntTy::I16)) => "dot_i16",
            _ => return f,
        };
        match self.sigs.lookup(m, other) {
            Some(ItemRef::Fn(g)) => g,
            _ => f,
        }
    }

    /// The `dot` that a program names, for one of the other two.
    pub(super) fn dot_named(&self, f: usize) -> usize {
        let info = &self.sigs.fns[f];
        if !info.name.starts_with("dot_") || self.sigs.modules[info.module].key != "std.vector" {
            return f;
        }
        match self.sigs.lookup(info.module, "dot") {
            Some(ItemRef::Fn(g)) => g,
            _ => f,
        }
    }
}
