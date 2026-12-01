//! Procedural macros for Nails. `#[derive(Model)]` is the Rust stand-in for
//! `class Post < ApplicationRecord`: it maps a struct onto a table by convention.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr, parse_macro_input};

/// Derives `nails::Model`, `nails::ToParam` and `serde::Serialize` for a struct.
///
/// The struct must have an `id: i64` field. The table name is the pluralized
/// snake_case struct name (`BlogPost` -> `blog_posts`) unless overridden with
/// `#[nails(table = "...")]`. `created_at` / `updated_at` fields are maintained
/// automatically, like Rails timestamps.
#[proc_macro_derive(Model, attributes(nails))]
pub fn derive_model(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(input) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let ident = &input.ident;
    let model_name = ident.to_string();

    let mut table = cruet::to_plural(&cruet::to_snake_case(&model_name));
    for attr in &input.attrs {
        if attr.path().is_ident("nails") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("table") {
                    table = meta.value()?.parse::<LitStr>()?.value();
                    Ok(())
                } else {
                    Err(meta.error("unsupported nails attribute"))
                }
            })?;
        }
    }
    let param_key = cruet::to_snake_case(&model_name);

    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(ident, "Model can only be derived for structs"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(ident, "Model requires named fields"));
    };

    let all: Vec<_> = fields.named.iter().map(|f| f.ident.clone().unwrap()).collect();
    if !all.iter().any(|f| f == "id") {
        return Err(syn::Error::new_spanned(ident, "Model requires an `id: i64` field"));
    }
    let columns: Vec<_> = all.iter().filter(|f| *f != "id").collect();
    let column_names: Vec<String> = columns.iter().map(|f| f.to_string()).collect();
    let all_names: Vec<String> = all.iter().map(|f| f.to_string()).collect();
    let field_count = all.len();

    let has_created = all.iter().any(|f| f == "created_at");
    let has_updated = all.iter().any(|f| f == "updated_at");
    let touch_created = has_created.then(|| quote! { if creating { self.created_at = now; } });
    let touch_updated = has_updated.then(|| quote! { self.updated_at = now; });

    Ok(quote! {
        impl ::nails::Model for #ident {
            const TABLE: &'static str = #table;
            const MODEL_NAME: &'static str = #model_name;
            const PARAM_KEY: &'static str = #param_key;
            const COLUMNS: &'static [&'static str] = &[#(#column_names),*];

            fn id(&self) -> i64 { self.id }
            fn set_id(&mut self, id: i64) { self.id = id; }

            fn from_row(row: &::nails::__private::rusqlite::Row<'_>) -> ::nails::__private::rusqlite::Result<Self> {
                Ok(Self { #( #all: row.get(#all_names)?, )* })
            }

            fn values(&self) -> Vec<::nails::__private::rusqlite::types::Value> {
                vec![ #( ::nails::record::to_value(&self.#columns) ),* ]
            }

            fn assign_attribute(&mut self, name: &str, value: &str) -> bool {
                match name {
                    #( #column_names => {
                        self.#columns = ::nails::params::FromParam::from_param(value).unwrap_or_default();
                        true
                    } )*
                    _ => false,
                }
            }

            #[allow(unused_variables)]
            fn touch(&mut self, now: ::nails::DateTime, creating: bool) {
                #touch_created
                #touch_updated
            }
        }

        impl ::nails::ToParam for #ident {
            fn to_param(&self) -> String { self.id.to_string() }
        }

        impl ::nails::__private::serde::Serialize for #ident {
            fn serialize<S: ::nails::__private::serde::Serializer>(&self, serializer: S) -> ::std::result::Result<S::Ok, S::Error> {
                use ::nails::__private::serde::ser::SerializeStruct;
                let mut state = serializer.serialize_struct(#model_name, #field_count)?;
                #( state.serialize_field(#all_names, &self.#all)?; )*
                state.end()
            }
        }
    })
}
