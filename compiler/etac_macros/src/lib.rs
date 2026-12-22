use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, parse_macro_input};

/// Implements `AstNode`.
///
/// - A struct returns its `node` field.
/// - An enum asks whichever variant it is: `Variant(inner)` defers to `inner`,
///   `Variant { node, .. }` returns `node`.
#[proc_macro_derive(AstNode)]
pub fn derive_ast_node(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(input).unwrap_or_else(Error::into_compile_error).into()
}

fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let body = match &input.data {
        Data::Struct(s) if has_node(&s.fields) => quote! { self.node },
        Data::Struct(_) => {
            return Err(Error::new_spanned(name, "`AstNode` needs a field named `node`"));
        }
        Data::Enum(e) => {
            let arms = e
                .variants
                .iter()
                .map(|v| {
                    let variant = &v.ident;
                    match &v.fields {
                        Fields::Unnamed(f) if f.unnamed.len() == 1 => Ok(quote! {
                            Self::#variant(inner) => ::etac_ast::AstNode::node(inner)
                        }),
                        fields if has_node(fields) => Ok(quote! {
                            Self::#variant { node, .. } => *node
                        }),
                        _ => Err(Error::new_spanned(
                            v,
                            "`AstNode` variants must be `Variant(inner)` or `Variant { node, .. }`",
                        )),
                    }
                })
                .collect::<syn::Result<Vec<_>>>()?;
            quote! { match self { #(#arms,)* } }
        }
        Data::Union(_) => {
            return Err(Error::new_spanned(name, "`AstNode` does not support unions"));
        }
    };

    Ok(quote! {
        impl #impl_generics ::etac_ast::AstNode for #name #ty_generics #where_clause {
            fn node(&self) -> ::etac_ast::Node {
                #body
            }
        }
    })
}

fn has_node(fields: &Fields) -> bool {
    fields.iter().any(|f| f.ident.as_ref().is_some_and(|id| id == "node"))
}
