use std::collections::{HashMap, HashSet};
use std::path::Path;

use syn::spanned::Spanned;
use syn::{Item, UseTree};

use super::idents::IntoWithSpan;
use super::{Span, SpanLocation};

#[derive(Debug)]
pub(super) struct ExplicitDropImpl {
    pub(super) targets: Vec<Vec<String>>,
    pub(super) span: Span,
}

pub(super) fn collect_explicit_drop_impls(
    file: &syn::File,
    fallback_location: &SpanLocation,
) -> Vec<ExplicitDropImpl> {
    let mut out = Vec::new();
    collect_from_items(
        &file.items,
        &[],
        fallback_location,
        fallback_location,
        &mut out,
    );
    out
}

fn collect_from_items(
    items: &[Item],
    module_path: &[String],
    entry_location: &SpanLocation,
    current_location: &SpanLocation,
    out: &mut Vec<ExplicitDropImpl>,
) {
    let aliases = collect_use_aliases(items, module_path);
    let local_traits = items
        .iter()
        .filter_map(|item| match item {
            Item::Trait(item) => Some(item.ident.to_string()),
            _ => None,
        })
        .collect::<HashSet<_>>();
    let local_names = items.iter().filter_map(item_name).collect::<HashSet<_>>();

    for item in items {
        match item {
            Item::Impl(item_impl)
                if is_explicit_drop_impl(item_impl, &aliases, &local_traits, &local_names) =>
            {
                let syn::Type::Path(target) = item_impl.self_ty.as_ref() else {
                    continue;
                };
                if target.qself.is_some() {
                    continue;
                }
                let targets = resolve_source_paths(&target.path, module_path, &aliases);
                if targets.is_empty() {
                    continue;
                }
                out.push(ExplicitDropImpl {
                    targets,
                    span: item_impl.span().spanned_into(current_location),
                });
            }
            Item::Mod(item_mod) => {
                let Some((_, child_items)) = item_mod.content.as_ref() else {
                    continue;
                };
                let mut child_path = module_path.to_vec();
                child_path.push(item_mod.ident.to_string());
                let child_location =
                    module_source_location(entry_location, &child_path, current_location);
                collect_from_items(
                    child_items,
                    &child_path,
                    entry_location,
                    &child_location,
                    out,
                );
            }
            _ => {}
        }
    }
}

pub(super) fn module_source_location(
    entry_location: &SpanLocation,
    module_path: &[String],
    inline_fallback: &SpanLocation,
) -> SpanLocation {
    let SpanLocation::FilePath(entry_path) = entry_location else {
        return inline_fallback.clone();
    };
    let entry_path = Path::new(entry_path);
    let Some(root) = (if entry_path.is_dir() {
        Some(entry_path)
    } else {
        entry_path.parent()
    }) else {
        return inline_fallback.clone();
    };

    let mut module_base = root.to_path_buf();
    for segment in module_path {
        module_base.push(segment);
    }
    let module_file = module_base.with_extension("rs");
    if module_file.exists() {
        return SpanLocation::FilePath(module_file.to_string_lossy().into());
    }
    let module_file = module_base.join("mod.rs");
    if module_file.exists() {
        return SpanLocation::FilePath(module_file.to_string_lossy().into());
    }

    inline_fallback.clone()
}

fn item_name(item: &Item) -> Option<String> {
    match item {
        Item::Const(item) => Some(item.ident.to_string()),
        Item::Enum(item) => Some(item.ident.to_string()),
        Item::Fn(item) => Some(item.sig.ident.to_string()),
        Item::Mod(item) => Some(item.ident.to_string()),
        Item::Static(item) => Some(item.ident.to_string()),
        Item::Struct(item) => Some(item.ident.to_string()),
        Item::Trait(item) => Some(item.ident.to_string()),
        Item::TraitAlias(item) => Some(item.ident.to_string()),
        Item::Type(item) => Some(item.ident.to_string()),
        Item::Union(item) => Some(item.ident.to_string()),
        _ => None,
    }
}

fn is_explicit_drop_impl(
    item_impl: &syn::ItemImpl,
    aliases: &HashMap<String, Vec<Vec<String>>>,
    local_traits: &HashSet<String>,
    local_names: &HashSet<String>,
) -> bool {
    let Some((trait_path, _)) = item_impl.trait_.as_ref() else {
        return false;
    };

    let segments = trait_path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>();
    if segments == ["Drop"] {
        return aliases
            .get("Drop")
            .map(|paths| paths.iter().any(|path| is_standard_drop_path(path)))
            .unwrap_or_else(|| !local_traits.contains("Drop"));
    }

    if is_standard_drop_path(&segments) {
        if trait_path.leading_colon.is_some() {
            return true;
        }
        return aliases
            .get(&segments[0])
            .map(|aliases| {
                aliases.iter().any(|alias| {
                    let mut resolved = alias.clone();
                    resolved.extend(segments[1..].iter().cloned());
                    is_standard_drop_path(&resolved)
                })
            })
            .unwrap_or_else(|| !local_names.contains(&segments[0]));
    }

    aliases.get(&segments[0]).is_some_and(|aliases| {
        aliases.iter().any(|alias| {
            let mut resolved = alias.clone();
            resolved.extend(segments[1..].iter().cloned());
            is_standard_drop_path(&resolved)
        })
    })
}

fn is_standard_drop_path(path: &[String]) -> bool {
    path == ["std", "ops", "Drop"] || path == ["core", "ops", "Drop"]
}

fn collect_use_aliases(
    items: &[Item],
    module_path: &[String],
) -> HashMap<String, Vec<Vec<String>>> {
    let mut aliases = HashMap::new();
    for _ in 0..=items.len() {
        let previous = aliases.clone();
        for item in items {
            match item {
                Item::Use(item_use) => {
                    collect_use_tree(&item_use.tree, Vec::new(), module_path, &mut aliases);
                }
                Item::ExternCrate(item) => {
                    let alias = item
                        .rename
                        .as_ref()
                        .map(|(_, alias)| alias)
                        .unwrap_or(&item.ident);
                    aliases.insert(alias.to_string(), vec![vec![item.ident.to_string()]]);
                }
                _ => {}
            }
        }
        if aliases == previous {
            break;
        }
    }
    aliases
}

fn collect_use_tree(
    tree: &UseTree,
    mut prefix: Vec<String>,
    module_path: &[String],
    aliases: &mut HashMap<String, Vec<Vec<String>>>,
) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            collect_use_tree(&path.tree, prefix, module_path, aliases);
        }
        UseTree::Name(name) => {
            prefix.push(name.ident.to_string());
            let targets = resolve_import_paths(&prefix, module_path, aliases);
            if !targets.is_empty() {
                aliases.insert(name.ident.to_string(), targets);
            }
        }
        UseTree::Rename(rename) => {
            prefix.push(rename.ident.to_string());
            let targets = resolve_import_paths(&prefix, module_path, aliases);
            if !targets.is_empty() {
                aliases.insert(rename.rename.to_string(), targets);
            }
        }
        UseTree::Group(group) => {
            for item in &group.items {
                collect_use_tree(item, prefix.clone(), module_path, aliases);
            }
        }
        UseTree::Glob(_) => {}
    }
}

fn resolve_import_paths(
    segments: &[String],
    module_path: &[String],
    aliases: &HashMap<String, Vec<Vec<String>>>,
) -> Vec<Vec<String>> {
    resolve_segments(segments, false, module_path, aliases, true)
}

fn resolve_source_paths(
    path: &syn::Path,
    module_path: &[String],
    aliases: &HashMap<String, Vec<Vec<String>>>,
) -> Vec<Vec<String>> {
    let segments = path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>();
    resolve_segments(
        &segments,
        path.leading_colon.is_some(),
        module_path,
        aliases,
        true,
    )
}

fn resolve_segments(
    segments: &[String],
    leading_colon: bool,
    module_path: &[String],
    aliases: &HashMap<String, Vec<Vec<String>>>,
    include_root_fallback: bool,
) -> Vec<Vec<String>> {
    let Some((first, rest)) = segments.split_first() else {
        return Vec::new();
    };
    if !leading_colon {
        if let Some(alias_targets) = aliases.get(first) {
            return alias_targets
                .iter()
                .map(|alias| {
                    let mut resolved = alias.clone();
                    resolved.extend(rest.iter().cloned());
                    resolved
                })
                .collect();
        }
    }

    let (mut resolved, mut index) = if leading_colon || first == "crate" {
        (Vec::new(), usize::from(first == "crate"))
    } else if first == "self" {
        (module_path.to_vec(), 1)
    } else {
        (module_path.to_vec(), 0)
    };

    if first != "self" {
        while segments
            .get(index)
            .is_some_and(|segment| segment == "super")
        {
            if resolved.pop().is_none() {
                return Vec::new();
            }
            index += 1;
        }
    }

    resolved.extend(segments[index..].iter().cloned());
    let mut candidates = vec![resolved];
    let has_explicit_root = leading_colon || matches!(first.as_str(), "crate" | "self" | "super");
    if include_root_fallback && !has_explicit_root && !module_path.is_empty() {
        let root_candidate = segments.to_vec();
        if root_candidate != candidates[0] {
            candidates.push(root_candidate);
        }
    }
    candidates
}
