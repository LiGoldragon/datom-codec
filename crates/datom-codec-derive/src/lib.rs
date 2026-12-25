use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, parse_macro_input};

fn fields<'a>(input: &'a DeriveInput, capability: &str) -> Result<&'a Fields, TokenStream> {
    match &input.data {
        Data::Struct(data) => Ok(&data.fields),
        _ => Err(
            syn::Error::new_spanned(&input.ident, format!("{capability} supports structs"))
                .into_compile_error()
                .into(),
        ),
    }
}

/// The added arm of an open enum: the one variant whose single field is an
/// `OpenEnumAdded<E, C>`, with `C` what every variant carries.
struct OpenArm<'a> {
    variant: &'a syn::Ident,
    added: &'a syn::Type,
    of: &'a syn::Type,
    carried: &'a syn::Type,
}

fn open_arm(data: &syn::DataEnum) -> Option<OpenArm<'_>> {
    data.variants.iter().find_map(|variant| {
        let Fields::Unnamed(fields) = &variant.fields else {
            return None;
        };
        if fields.unnamed.len() != 1 {
            return None;
        }
        let added = &fields.unnamed[0].ty;
        let syn::Type::Path(path) = added else {
            return None;
        };
        let segment = path.path.segments.last()?;
        if segment.ident != "OpenEnumAdded" {
            return None;
        }
        let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
            return None;
        };
        let mut types = arguments.args.iter().filter_map(|argument| match argument {
            syn::GenericArgument::Type(ty) => Some(ty),
            _ => None,
        });
        let of = types.next()?;
        let carried = types.next()?;
        Some(OpenArm {
            variant: &variant.ident,
            added,
            of,
            carried,
        })
    })
}

fn carries_nothing(ty: &syn::Type) -> bool {
    matches!(ty, syn::Type::Tuple(tuple) if tuple.elems.is_empty())
}

#[proc_macro_derive(OpenEnum)]
pub fn open_enum(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let Data::Enum(data) = &input.data else {
        return syn::Error::new_spanned(name, "OpenEnum supports enums")
            .into_compile_error()
            .into();
    };
    let Some(arm) = open_arm(data) else {
        return syn::Error::new_spanned(
            name,
            "an open enum holds one `OpenEnumAdded<Self, Carried>` arm",
        )
        .into_compile_error()
        .into();
    };
    let added_variant = arm.variant;
    let added = arm.added;
    let of = arm.of;
    let carried = arm.carried;
    let nothing = carries_nothing(carried);
    let fixed: Vec<_> = data
        .variants
        .iter()
        .filter(|variant| &variant.ident != added_variant)
        .collect();
    for variant in &fixed {
        let shaped = match &variant.fields {
            Fields::Unit => nothing,
            Fields::Unnamed(fields) => !nothing && fields.unnamed.len() == 1,
            Fields::Named(_) => false,
        };
        if !shaped {
            return syn::Error::new_spanned(
                &variant.ident,
                "every variant of an open enum carries the one carried type, or nothing",
            )
            .into_compile_error()
            .into();
        }
    }
    for variant in &fixed {
        if !variant
            .ident
            .to_string()
            .starts_with(|glyph: char| glyph.is_ascii_uppercase())
        {
            return syn::Error::new_spanned(
                &variant.ident,
                "a fixed variant of an open enum begins with an ASCII capital; an uncapitalized word is a minted one",
            )
            .into_compile_error()
            .into();
        }
    }
    let spellings: Vec<_> = fixed
        .iter()
        .map(|variant| variant.ident.to_string())
        .collect();
    let idents: Vec<_> = fixed.iter().map(|variant| &variant.ident).collect();
    let minting = if nothing {
        quote!(::datom_codec::OpenEnumMinting::Bare)
    } else {
        quote!(::datom_codec::OpenEnumMinting::Unformed)
    };
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let (naming, word_patterns, carried_arms) = if nothing {
        (
            quote!(#(#spellings => ::std::result::Result::Ok(Self::#idents),)*),
            quote!(#(Self::#idents => #spellings,)*),
            quote!(#(Self::#idents => &(),)*),
        )
    } else {
        (
            quote!(#(#spellings => ::std::result::Result::Ok(Self::#idents(carried)),)*),
            quote!(#(Self::#idents(_) => #spellings,)*),
            quote!(#(Self::#idents(carried) => carried,)*),
        )
    };
    quote! {
        impl #impl_generics ::datom_codec::OpenEnum for #name #ty_generics #where_clause {
            type Carried = #carried;
            const FIXED: &'static [&'static str] = &[#(#spellings),*];
            const MINTING: ::datom_codec::OpenEnumMinting = #minting;
            fn named(word: &str, carried: #carried) -> ::std::result::Result<Self, ::datom_codec::OpenEnumRefusal> {
                match word {
                    #naming
                    _ => ::std::result::Result::Ok(Self::#added_variant(<#added as ::datom_codec::OpenEnumAdding<#of, #carried>>::adding(word, carried)?)),
                }
            }
            fn variant_name(&self) -> &str {
                match self {
                    #word_patterns
                    Self::#added_variant(added) => ::std::convert::AsRef::<str>::as_ref(<#added as ::datom_codec::OpenEnumAdding<#of, #carried>>::variant_name(added)),
                }
            }
            fn carried(&self) -> &#carried {
                match self {
                    #carried_arms
                    Self::#added_variant(added) => <#added as ::datom_codec::OpenEnumAdding<#of, #carried>>::carried(added),
                }
            }
        }
    }
    .into()
}

#[proc_macro_derive(Compositional)]
pub fn compositional(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    if let Data::Enum(data) = &input.data {
        if let Some(arm) = open_arm(data) {
            let carried = arm.carried;
            let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
            let refusal =
                quote!(
                    |_| <::datom_codec::Error as ::datom_codec::ErrorRaising>::composition(
                        datom.path.clone(),
                        ::datom_codec::ErrorKind::Variant {
                            expected: ::std::borrow::ToOwned::to_owned(stringify!(#name)),
                            found: ::std::borrow::ToOwned::to_owned(word)
                        }
                    )
                );
            let reading = if carries_nothing(carried) {
                quote! {
                    use ::datom_codec::Budgeted;
                    budget.spend(&datom.path)?;
                    let ::datom_codec::Form::Bare(word) = &datom.form else {
                        return ::std::result::Result::Err(<::datom_codec::Error as ::datom_codec::ErrorRaising>::composition(datom.path.clone(), ::datom_codec::ErrorKind::Form { expected: ::std::borrow::ToOwned::to_owned("Bare"), found: ::std::borrow::ToOwned::to_owned(::datom_codec::Naming::form_name(&datom.form)) }));
                    };
                    <Self as ::datom_codec::OpenEnum>::named(word, ()).map_err(#refusal)
                }
            } else {
                quote! {
                    use ::datom_codec::Variantizing;
                    let (word, body) = datom.variant(budget, "Variant")?;
                    let carried = <#carried as ::datom_codec::Composing>::compose(body, budget)?;
                    <Self as ::datom_codec::OpenEnum>::named(word, carried).map_err(#refusal)
                }
            };
            return quote! {
                impl #impl_generics ::datom_codec::Composing for #name #ty_generics #where_clause {
                    fn compose(datom: &::datom_codec::Datom, budget: &mut ::datom_codec::Budget) -> ::std::result::Result<Self, ::datom_codec::Error> {
                        #reading
                    }
                }
            }.into();
        }
        let mut bounded_generics = input.generics.clone();
        for parameter in &input.generics.params {
            if let syn::GenericParam::Type(parameter) = parameter {
                let ident = &parameter.ident;
                bounded_generics
                    .make_where_clause()
                    .predicates
                    .push(syn::parse_quote!(#ident: ::datom_codec::Composing));
            }
        }
        let (impl_generics, ty_generics, where_clause) = bounded_generics.split_for_impl();
        let unit_arms = data.variants.iter().filter_map(|variant| {
            if !variant.fields.is_empty() {
                return None;
            }
            let build = match variant.fields {
                Fields::Named(_) => quote!({}),
                Fields::Unnamed(_) => quote!(()),
                Fields::Unit => quote!(),
            };
            let spelling = variant.ident.to_string();
            let name = &variant.ident;
            Some(quote!(#spelling => ::std::result::Result::Ok(Self::#name #build)))
        });
        let arms = data.variants.iter().filter(|variant| !variant.fields.is_empty()).map(|variant| {
            let variant_name = &variant.ident;
            let spelling = variant_name.to_string();
            let fields = &variant.fields;
            let bindings: Vec<_> = (0..fields.len()).map(|index| syn::Ident::new(&format!("field_{index}"), proc_macro2::Span::call_site())).collect();
            let build = match fields { Fields::Named(named) => { let names = named.named.iter().map(|field| field.ident.as_ref().unwrap()); quote!(Self::#variant_name { #(#names: #bindings),* }) }, Fields::Unnamed(_) => quote!(Self::#variant_name(#(#bindings),*)), Fields::Unit => quote!(Self::#variant_name) };
            let count = fields.len();
            if count == 1 {
                let binding = &bindings[0];
                quote!(#spelling => { let #binding = body.compose(budget)?; ::std::result::Result::Ok(#build) })
            } else {
                let types = fields.iter().map(|field| &field.ty);
                quote!(#spelling => { let (#(#bindings),*) = ::datom_codec::Composable::compose_positions::<(#(#types,)*)>(body, budget)?; ::std::result::Result::Ok(#build) })
            }
        });
        return quote! {
            impl #impl_generics ::datom_codec::Composing for #name #ty_generics #where_clause {
                fn compose(datom: &::datom_codec::Datom, budget: &mut ::datom_codec::Budget) -> ::std::result::Result<Self, ::datom_codec::Error> {
                    use ::datom_codec::{Budgeted, Composable, Variantizing};
                    match &datom.form {
                        ::datom_codec::Form::Bare(head) => { budget.spend(&datom.path)?; match head.as_str() { #(#unit_arms,)* other => ::std::result::Result::Err(<::datom_codec::Error as ::datom_codec::ErrorRaising>::composition(datom.path.clone(), ::datom_codec::ErrorKind::Variant { expected: stringify!(#name).to_owned(), found: other.to_owned() })) } },
                        _ => { let (head, body) = datom.variant(budget, "Variant")?; match head { #(#arms,)* other => ::std::result::Result::Err(<::datom_codec::Error as ::datom_codec::ErrorRaising>::composition(datom.path.clone(), ::datom_codec::ErrorKind::Variant { expected: stringify!(#name).to_owned(), found: other.to_owned() })) } }
                    }
                }
            }
        }.into();
    }
    let fields = match fields(&input, "Compositional") {
        Ok(fields) => fields,
        Err(error) => return error,
    };
    let mut bounded_generics = input.generics.clone();
    for parameter in &input.generics.params {
        if let syn::GenericParam::Type(parameter) = parameter {
            let ident = &parameter.ident;
            bounded_generics
                .make_where_clause()
                .predicates
                .push(syn::parse_quote!(#ident: ::datom_codec::Composing));
        }
    }
    let (impl_generics, ty_generics, where_clause) = bounded_generics.split_for_impl();
    if matches!(fields, Fields::Unnamed(fields) if fields.unnamed.len() == 1) {
        let ty = &fields.iter().next().unwrap().ty;
        return quote! {
            impl #impl_generics ::datom_codec::Composing for #name #ty_generics #where_clause {
                fn compose(datom: &::datom_codec::Datom, budget: &mut ::datom_codec::Budget) -> ::std::result::Result<Self, ::datom_codec::Error> {
                    ::std::result::Result::Ok(Self(<#ty as ::datom_codec::Composing>::compose(datom, budget)?))
                }
            }
        }.into();
    }
    let reads = fields.iter().enumerate().map(|(index, field)| {
        let ty = &field.ty;
        let binding = syn::Ident::new(&format!("field_{index}"), proc_macro2::Span::call_site());
        quote!(let #binding: #ty = positions.position()?;)
    });
    let bindings: Vec<_> = (0..fields.len())
        .map(|index| syn::Ident::new(&format!("field_{index}"), proc_macro2::Span::call_site()))
        .collect();
    let build = match fields {
        Fields::Named(named) => {
            let names = named
                .named
                .iter()
                .map(|field| field.ident.as_ref().unwrap());
            quote!(Self { #(#names: #bindings),* })
        }
        Fields::Unnamed(_) => quote!(Self(#(#bindings),*)),
        Fields::Unit => quote!(Self),
    };
    let arity = fields.len();
    quote! {
        impl #impl_generics ::datom_codec::Compositional for #name #ty_generics #where_clause {
            const ARITY: ::datom_codec::Integer = #arity as ::datom_codec::Integer;
            fn from_positions(mut positions: ::datom_codec::Positions<'_>) -> ::std::result::Result<Self, ::datom_codec::Error> {
                use ::datom_codec::Positional;
                #(#reads)* ::std::result::Result::Ok(#build)
            }
        }
        impl #impl_generics ::datom_codec::Composing for #name #ty_generics #where_clause {
            fn compose(datom: &::datom_codec::Datom, budget: &mut ::datom_codec::Budget) -> ::std::result::Result<Self, ::datom_codec::Error> {
                ::datom_codec::Composable::compose_positions(datom, budget)
            }
        }
    }.into()
}

#[proc_macro_derive(Datomizable)]
pub fn datomizable(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    if let Data::Enum(data) = &input.data {
        if let Some(arm) = open_arm(data) {
            let carried = arm.carried;
            let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
            let writing = if carries_nothing(carried) {
                quote!(::datom_codec::Datom {
                    path: at,
                    form: ::datom_codec::Form::Bare(::std::borrow::ToOwned::to_owned(
                        <Self as ::datom_codec::OpenEnum>::variant_name(self)
                    ))
                })
            } else {
                quote! {
                    use ::datom_codec::{Branchable, Variantizing};
                    <#carried as ::datom_codec::Datomizable>::datomize(<Self as ::datom_codec::OpenEnum>::carried(self), at.child(1)).named_variant(at, <Self as ::datom_codec::OpenEnum>::variant_name(self))
                }
            };
            return quote! {
                impl #impl_generics ::datom_codec::Datomizable for #name #ty_generics #where_clause {
                    fn datomize(&self, at: ::datom_codec::Path) -> ::datom_codec::Datom {
                        #writing
                    }
                }
            }.into();
        }
        let mut bounded_generics = input.generics.clone();
        for parameter in &input.generics.params {
            if let syn::GenericParam::Type(parameter) = parameter {
                let ident = &parameter.ident;
                bounded_generics
                    .make_where_clause()
                    .predicates
                    .push(syn::parse_quote!(#ident: ::datom_codec::Datomizable));
            }
        }
        let (impl_generics, ty_generics, where_clause) = bounded_generics.split_for_impl();
        let arms = data.variants.iter().map(|variant| {
            let variant_name = &variant.ident;
            let spelling = variant_name.to_string();
            let bindings: Vec<_> = (0..variant.fields.len()).map(|index| syn::Ident::new(&format!("field_{index}"), proc_macro2::Span::call_site())).collect();
            let pattern = match &variant.fields { Fields::Named(named) => { let names = named.named.iter().map(|field| field.ident.as_ref().unwrap()); quote!(Self::#variant_name { #(#names: #bindings),* }) }, Fields::Unnamed(_) => quote!(Self::#variant_name(#(#bindings),*)), Fields::Unit => quote!(Self::#variant_name) };
            let body = match variant.fields.len() {
                1 => { let binding = &bindings[0]; quote!((#binding).datomize(at.child(1))) },
                _ => quote!((#(#bindings,)*).datomize(at.child(1))),
            };
            if variant.fields.is_empty() {
                quote!(#pattern => ::datom_codec::Datom { path: at.clone(), form: ::datom_codec::Form::Bare(#spelling.to_owned()) })
            } else {
                quote!(
                    #pattern => ::datom_codec::Datom {
                        path: at.clone(),
                        form: ::datom_codec::Form::FormVariant(::datom_codec::FormVariant {
                            symbol: ::datom_codec::Symbol(#spelling.to_owned()),
                            datom: ::std::boxed::Box::new(#body),
                        }),
                    }
                )
            }
        });
        return quote! {
            impl #impl_generics ::datom_codec::Datomizable for #name #ty_generics #where_clause {
                fn datomize(&self, at: ::datom_codec::Path) -> ::datom_codec::Datom {
                    use ::datom_codec::{Datomizable, Branchable};
                    match self { #(#arms),* }
                }
            }
        }
        .into();
    }
    let fields = match fields(&input, "Datomizable") {
        Ok(fields) => fields,
        Err(error) => return error,
    };
    let mut bounded_generics = input.generics.clone();
    for parameter in &input.generics.params {
        if let syn::GenericParam::Type(parameter) = parameter {
            let ident = &parameter.ident;
            bounded_generics
                .make_where_clause()
                .predicates
                .push(syn::parse_quote!(#ident: ::datom_codec::Datomizable));
        }
    }
    let (impl_generics, ty_generics, where_clause) = bounded_generics.split_for_impl();
    if matches!(fields, Fields::Unnamed(fields) if fields.unnamed.len() == 1) {
        return quote! {
            impl #impl_generics ::datom_codec::Datomizable for #name #ty_generics #where_clause {
                fn datomize(&self, at: ::datom_codec::Path) -> ::datom_codec::Datom {
                    ::datom_codec::Datomizable::datomize(&self.0, at)
                }
            }
        }
        .into();
    }
    let values: Vec<_> = fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let value = match &field.ident {
                Some(name) => quote!(&self.#name),
                None => {
                    let index = syn::Index::from(index);
                    quote!(&self.#index)
                }
            };
            quote!((#value).datomize(at.child(#index as ::datom_codec::Integer)))
        })
        .collect();
    quote! {
        impl #impl_generics ::datom_codec::Datomizable for #name #ty_generics #where_clause {
            fn datomize(&self, at: ::datom_codec::Path) -> ::datom_codec::Datom {
                use ::datom_codec::{Datomizable, Branchable};
                ::datom_codec::Datom { path: at.clone(), form: ::datom_codec::Form::Struct(::std::vec![#(#values),*]) }
            }
        }
    }.into()
}
