//! Procedural macros for Nails. `#[derive(Model)]` is the Rust stand-in for
//! `class Post < ApplicationRecord`: it maps a struct onto a table by convention.

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, Ident, LitStr, Path, parse_macro_input};

/// Derives `nails::Model`, `nails::ToParam` and `serde::Serialize` for a struct.
///
/// The struct must have an `id: i64` field. The table name is the pluralized
/// snake_case struct name (`BlogPost` -> `blog_posts`) unless overridden with
/// `#[nails(table = "...")]`. `created_at` / `updated_at` fields are maintained
/// automatically, like Rails timestamps.
///
/// Associations:
/// - `#[has_many(Comment)]` on the struct adds `post.comments()`; add
///   `dependent = destroy` to destroy them with the parent, and
///   `foreign_key = "author_id"` to override the `post_id` default.
/// - `#[belongs_to(Post)]` on a `post_id: i64` field adds `comment.post()` and
///   the "Post must exist" validation. Add `optional` to skip the validation.
///
/// Callbacks: add `#[nails(callbacks)]` and implement `nails::Callbacks`.
#[proc_macro_derive(Model, attributes(nails, has_many, belongs_to))]
pub fn derive_model(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(input) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

struct HasMany {
    model: Path,
    foreign_key: Option<String>,
    dependent_destroy: bool,
}

struct BelongsTo {
    model: Path,
    field: Ident,
    optional: bool,
}

fn last_ident(path: &Path) -> String {
    path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default()
}

fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let ident = &input.ident;
    let model_name = ident.to_string();

    let mut table = cruet::to_plural(&cruet::to_snake_case(&model_name));
    let mut has_callbacks = false;
    let mut has_many = vec![];
    for attr in &input.attrs {
        if attr.path().is_ident("nails") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("table") {
                    table = meta.value()?.parse::<LitStr>()?.value();
                } else if meta.path.is_ident("callbacks") {
                    has_callbacks = true;
                } else {
                    return Err(meta.error("expected `table = \"...\"` or `callbacks`"));
                }
                Ok(())
            })?;
        } else if attr.path().is_ident("has_many") {
            let mut assoc: Option<HasMany> = None;
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("dependent") {
                    let v: Ident = meta.value()?.parse()?;
                    if v != "destroy" {
                        return Err(meta.error("only `dependent = destroy` is supported"));
                    }
                    assoc.as_mut().ok_or_else(|| meta.error("name the model first"))?.dependent_destroy = true;
                } else if meta.path.is_ident("foreign_key") {
                    let v: LitStr = meta.value()?.parse()?;
                    assoc.as_mut().ok_or_else(|| meta.error("name the model first"))?.foreign_key = Some(v.value());
                } else if assoc.is_none() {
                    assoc = Some(HasMany { model: meta.path.clone(), foreign_key: None, dependent_destroy: false });
                } else {
                    return Err(meta.error("expected `dependent = destroy` or `foreign_key = \"...\"`"));
                }
                Ok(())
            })?;
            has_many.push(assoc.ok_or_else(|| syn::Error::new_spanned(attr, "expected #[has_many(Model)]"))?);
        }
    }
    let param_key = cruet::to_snake_case(&model_name);

    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(ident, "Model can only be derived for structs"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(ident, "Model requires named fields"));
    };

    let mut belongs_to = vec![];
    for f in &fields.named {
        for attr in f.attrs.iter().filter(|a| a.path().is_ident("belongs_to")) {
            let mut assoc: Option<BelongsTo> = None;
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("optional") && assoc.is_some() {
                    assoc.as_mut().unwrap().optional = true;
                } else if assoc.is_none() {
                    assoc = Some(BelongsTo { model: meta.path.clone(), field: f.ident.clone().unwrap(), optional: false });
                } else {
                    return Err(meta.error("expected `optional`"));
                }
                Ok(())
            })?;
            belongs_to.push(assoc.ok_or_else(|| syn::Error::new_spanned(attr, "expected #[belongs_to(Model)]"))?);
        }
    }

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

    // has_many: post.comments() -> Relation<Comment>
    let has_many_methods = has_many.iter().map(|a| {
        let model = &a.model;
        let method = format_ident!("{}", cruet::to_plural(&cruet::to_snake_case(&last_ident(model))));
        let fk = a.foreign_key.clone().unwrap_or_else(|| format!("{param_key}_id"));
        quote! {
            pub fn #method(&self) -> ::nails::Relation<#model> {
                ::nails::Relation::<#model>::new().scoped(#fk, self.id)
            }
        }
    });
    let dependents = has_many.iter().filter(|a| a.dependent_destroy).map(|a| {
        let method = format_ident!("{}", cruet::to_plural(&cruet::to_snake_case(&last_ident(&a.model))));
        quote! {
            for child in self.#method().load()? {
                ::nails::Model::destroy(&child)?;
            }
        }
    });

    // belongs_to: comment.post() -> Result<Post>
    let belongs_to_methods = belongs_to.iter().map(|a| {
        let model = &a.model;
        let field = &a.field;
        let name = field.to_string();
        let method = format_ident!("{}", name.strip_suffix("_id").unwrap_or(&name));
        quote! {
            pub fn #method(&self) -> ::nails::Result<#model> {
                <#model as ::nails::Model>::find(self.#field)
            }
        }
    });
    let belongs_to_checks = belongs_to.iter().filter(|a| !a.optional).map(|a| {
        let model = &a.model;
        let field = &a.field;
        let name = field.to_string();
        let attr = name.strip_suffix("_id").unwrap_or(&name).to_string();
        let message = "must exist";
        quote! {
            if !<#model as ::nails::Model>::exists(self.#field).unwrap_or(false) {
                errors.add(#attr, #message);
            }
        }
    });

    let callbacks_impl = (!has_callbacks).then(|| quote! { impl ::nails::Callbacks for #ident {} });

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

            #[allow(unused_variables)]
            fn validate_associations(&self, errors: &mut ::nails::Errors) {
                #( #belongs_to_checks )*
            }

            fn destroy_dependents(&self) -> ::nails::Result<()> {
                #( #dependents )*
                Ok(())
            }
        }

        impl #ident {
            #( #has_many_methods )*
            #( #belongs_to_methods )*
        }

        #callbacks_impl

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
