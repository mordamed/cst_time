use proc_macro::TokenStream;
use proc_macro2::{Ident, Span};
use quote::quote;
use syn::{parse_macro_input, parse_quote, FnArg, ItemFn, Pat, Stmt};

/// Enables FEAT_DIT (`PSTATE.DIT`) for the whole body of the annotated function.
///
/// The `asm!` that toggles DIT orders memory side effects, but not pure register
/// computations: without extra care LLVM is free to schedule a secret-dependent
/// `udiv` before `msr DIT, #1` or after the restoring `msr DIT, xN`, leaving the
/// DIT region empty. The expansion therefore pins the body between the two:
///
/// ```ignore
/// fn f(a: A, b: B) -> R {
///     let _guard = ::cst_time::DitGuard::enable();   // msr DIT, #1
///     let a = ::core::hint::black_box(a);            // inputs only exist after DIT is on
///     let b = ::core::hint::black_box(b);
///     let __ret = ::core::hint::black_box((move || { /* body */ })());
///     __ret                                          // result exists before DIT is restored
/// }                                                  // _guard dropped: msr DIT, xN
/// ```
///
/// The closure keeps `return` and `?` in the body local to it, so every exit
/// path goes through the output barrier.
///
/// `_guard` and `__cst_time_ret` are created with `Span::mixed_site()`, i.e.
/// with `macro_rules!`-style hygiene: the user's body (which keeps its
/// call-site spans) cannot name them. Without this, the body could
/// `mem::forget(_guard)` or move it out of the region, and DIT would never be
/// restored. The input pins keep call-site spans on purpose, so the body sees
/// the rebound arguments. Limits: `self` and destructuring
/// patterns are not pinned (their uses can still be hoisted), `async fn` is
/// rejected, and `black_box` is a best-effort optimisation barrier, not a
/// language guarantee: the emitted assembly remains the only authority.
#[proc_macro_attribute]
pub fn cst_time(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut function = parse_macro_input!(item as ItemFn);

    if let Some(asyncness) = &function.sig.asyncness {
        return syn::Error::new_spanned(asyncness, "#[cst_time] does not support async fn")
            .to_compile_error()
            .into();
    }

    // Input barriers: rebind each plain `name: Type` argument through black_box.
    // The `mut` of a parameter moves to the rebinding: the original binding is
    // only read once (by black_box), so keeping `mut` on it would raise an
    // `unused_mut` warning in user code. `mut` on a by-value parameter is not
    // part of the function's type, so callers see no difference.
    let pins: Vec<Stmt> = function
        .sig
        .inputs
        .iter_mut()
        .filter_map(|arg| match arg {
            FnArg::Typed(pat_type) => match &mut *pat_type.pat {
                Pat::Ident(pi) if pi.by_ref.is_none() && pi.subpat.is_none() => {
                    let ident = pi.ident.clone();
                    let mutability = pi.mutability.take();
                    Some(parse_quote! {
                        let #mutability #ident = ::core::hint::black_box(#ident);
                    })
                }
                _ => None,
            },
            FnArg::Receiver(_) => None,
        })
        .collect();

    // Hygienic (mixed-site) names: unreachable from the user's body.
    let guard = Ident::new("_guard", Span::mixed_site());
    let ret = Ident::new("__cst_time_ret", Span::mixed_site());

    let body = &function.block;
    function.block = parse_quote!({
        let #guard = ::cst_time::DitGuard::enable();
        #(#pins)*
        #[allow(clippy::redundant_closure_call)]
        let #ret = ::core::hint::black_box((move || #body)());
        #ret
    });

    quote!(#function).into()
}
