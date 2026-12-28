use crate::parser::subparser::{ManagedSource, SourceKind};
use crate::utils::matcher::NodeSelector;
use crate::Proxy;

#[derive(Debug, Clone, Default)]
pub struct NodePolicy {
    pub pools: Vec<String>,
    pub regions: Vec<String>,
    pub drop_pools: Vec<String>,
    pub source_roles: Vec<String>,
    pub quanx_resources: Vec<String>,
    pub reserved_names: Vec<String>,
}

impl NodePolicy {
    pub(crate) fn quanx_resources(&self) -> Result<Vec<(&str, Vec<NodeSelector<'_>>)>, String> {
        let resources = compile_assignments(&self.quanx_resources)?;
        let mut ids = std::collections::HashSet::new();
        for (id, _) in &resources {
            if id.len() > 32
                || !id.starts_with(|c: char| c.is_ascii_lowercase())
                || !id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                || !ids.insert(*id)
            {
                return Err("Invalid or duplicate Quantumult X resource ID".into());
            }
        }
        Ok(resources)
    }

    pub fn validate_sources(&self, sources: &[ManagedSource]) -> Result<(), usize> {
        if self.source_roles.is_empty() {
            return Ok(());
        }
        for (position, source) in sources.iter().enumerate() {
            if source.kind == SourceKind::Subscription
                && self.source_roles.iter().filter(|role| source.tags.contains(role)).count() != 1
            {
                return Err(position + 1);
            }
        }
        Ok(())
    }

    pub fn apply(&self, nodes: &mut Vec<Proxy>) -> Result<(), String> {
        let pools = compile_assignments(&self.pools)?;
        let regions = compile_assignments(&self.regions)?;
        for node in nodes.iter_mut() {
            node.pool = assign(&pools, node);
            node.region = assign(&regions, node);
        }
        nodes.retain(|node| {
            node.pool.as_ref().is_none_or(|pool| !self.drop_pools.contains(pool))
        });
        Ok(())
    }
}

type Assignment<'a> = (&'a str, Vec<NodeSelector<'a>>);

fn compile_assignments(rules: &[String]) -> Result<Vec<Assignment<'_>>, String> {
    rules.iter().map(|rule| {
        let mut fields = rule.split('`').map(str::trim);
        let name = fields.next().unwrap_or_default();
        let conditions = fields.map(NodeSelector::compile).collect::<Vec<_>>();
        if name.is_empty() || conditions.is_empty() || conditions.iter().any(|selector| !selector.is_valid()) {
            return Err("Invalid node classification rule".into());
        }
        Ok((name, conditions))
    }).collect()
}

fn assign(rules: &[Assignment<'_>], node: &Proxy) -> Option<String> {
    rules.iter().find_map(|(name, conditions)| {
        conditions.iter().all(|selector| selector.matches(node)).then(|| (*name).to_owned())
    })
}
