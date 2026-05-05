use hashbrown::HashMap;
use std::fmt::Write as FmtWrite;
use std::fs;
use std::io;
use std::path::Path;

pub type NodeId = usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomType {
    Start,
    Unknown,
    Merchant,
    Treasure,
    Rest,
    Enemy,
    Elite,
    Boss,
}

#[derive(Debug, Clone)]
pub struct MapNode {
    pub id: NodeId,
    pub layer: usize,
    pub column: usize,
    pub room_type: RoomType,
    pub next: Vec<NodeId>,
}

#[derive(Debug, Clone)]
pub struct RoadMap {
    pub nodes: HashMap<NodeId, MapNode>,
    pub layers: HashMap<usize, Vec<NodeId>>,
    next_id: NodeId,
}

impl RoadMap {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            layers: HashMap::new(),
            next_id: 0,
        }
    }

    pub fn generate_from_constraint_file(layer_count: usize, constraint_path: &str) -> Self {
        let constraints = MapConstraints::from_file(constraint_path);
        Self::generate_with_constraints(layer_count, &constraints)
    }

    pub fn generate(layer_count: usize, max_nodes_per_layer: usize) -> Self {
        let constraints = MapConstraints::from_file("src/dst_algo/map_constraint.toml");
        let mut constraints = constraints;
        constraints.max_node_each_layer = max_nodes_per_layer;

        Self::generate_with_constraints(layer_count, &constraints)
    }

    fn generate_with_constraints(layer_count: usize, constraints: &MapConstraints) -> Self {
        let max_nodes_per_layer = constraints.max_node_each_layer;
        assert!(
            layer_count >= 2,
            "road map needs at least start and boss layers"
        );
        assert!(
            max_nodes_per_layer > 0,
            "max_nodes_per_layer must be greater than 0"
        );

        let mut map = Self::new();
        let start = map.add_node(0, max_nodes_per_layer / 2, RoomType::Start);

        for layer in 1..layer_count - 1 {
            let node_count = nodes_for_layer(layer, max_nodes_per_layer);

            for column in 0..node_count {
                map.add_node(layer, column, fallback_room_type_for(layer, column));
            }
        }

        let boss = map.add_node(layer_count - 1, max_nodes_per_layer / 2, RoomType::Boss);

        for layer in 0..layer_count - 1 {
            map.connect_layer(layer);
        }

        for node_id in map.layers[&1].clone() {
            map.add_edge(start, node_id);
        }

        let before_boss_layer = layer_count - 2;
        for node_id in map.layers[&before_boss_layer].clone() {
            map.add_edge(node_id, boss);
        }

        map.ensure_every_non_root_node_has_parent();
        map.apply_constraints(constraints);

        map
    }

    pub fn add_node(&mut self, layer: usize, column: usize, room_type: RoomType) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;

        self.nodes.insert(
            id,
            MapNode {
                id,
                layer,
                column,
                room_type,
                next: Vec::new(),
            },
        );
        self.layers.entry(layer).or_default().push(id);

        id
    }

    pub fn add_edge(&mut self, from: NodeId, to: NodeId) {
        let from_layer = self.nodes[&from].layer;
        let to_layer = self.nodes[&to].layer;
        assert!(
            from_layer < to_layer,
            "DAG edge must point to a later layer"
        );

        let from_node = self.nodes.get_mut(&from).expect("from node must exist");
        if !from_node.next.contains(&to) {
            from_node.next.push(to);
        }
    }

    pub fn next_nodes(&self, node_id: NodeId) -> &[NodeId] {
        &self.nodes[&node_id].next
    }

    pub fn nodes_at_layer(&self, layer: usize) -> &[NodeId] {
        self.layers.get(&layer).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn indegrees(&self) -> HashMap<NodeId, usize> {
        let mut indegrees = self
            .nodes
            .keys()
            .map(|node_id| (*node_id, 0))
            .collect::<HashMap<_, _>>();

        for node in self.nodes.values() {
            for next_id in &node.next {
                *indegrees.get_mut(next_id).expect("next node must exist") += 1;
            }
        }

        indegrees
    }

    pub fn print(&self) {
        let mut layers = self.layers.keys().copied().collect::<Vec<_>>();
        layers.sort();

        for layer in layers {
            println!("layer {}", layer);

            let mut node_ids = self.layers[&layer].clone();
            node_ids.sort_by_key(|node_id| self.nodes[node_id].column);

            for node_id in node_ids {
                let node = &self.nodes[&node_id];
                println!(
                    "  #{:<3} col={} {:?} -> {:?}",
                    node.id, node.column, node.room_type, node.next
                );
            }
        }
    }

    pub fn write_svg<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        fs::write(path, self.to_svg())
    }

    pub fn to_svg(&self) -> String {
        let layer_gap = 92;
        let column_gap = 112;
        let margin = 64;
        let radius = 22;
        let max_layer = self.layers.keys().copied().max().unwrap_or(0);
        let max_layer_width = self.layers.values().map(Vec::len).max().unwrap_or(1);
        let width = margin * 2 + column_gap * max_layer_width.saturating_sub(1);
        let height = margin * 2 + layer_gap * max_layer;
        let positions = self.node_positions(width, height, margin, layer_gap, column_gap);

        let mut svg = String::new();
        let _ = writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#
        );
        let _ = writeln!(
            svg,
            r##"<rect width="100%" height="100%" fill="#b99a6b"/>"##
        );
        let _ = writeln!(
            svg,
            r##"<text x="{margin}" y="34" font-family="monospace" font-size="18" fill="#2b2118">Road Map DAG</text>"##
        );

        for node in self.nodes.values() {
            let (x1, y1) = positions[&node.id];

            for next_id in &node.next {
                let (x2, y2) = positions[next_id];
                let _ = writeln!(
                    svg,
                    r##"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="#5b4a38" stroke-width="3" stroke-linecap="round" stroke-dasharray="7 8" opacity="0.55"/>"##
                );
            }
        }

        let mut layers = self.layers.keys().copied().collect::<Vec<_>>();
        layers.sort();

        for layer in layers {
            let mut node_ids = self.layers[&layer].clone();
            node_ids.sort_by_key(|node_id| self.nodes[node_id].column);

            for node_id in node_ids {
                let node = &self.nodes[&node_id];
                let (x, y) = positions[&node.id];
                let _ = writeln!(
                    svg,
                    r##"<circle cx="{x}" cy="{y}" r="{radius}" fill="{}" stroke="#2b2118" stroke-width="4"/>"##,
                    room_fill(&node.room_type)
                );
                let _ = writeln!(
                    svg,
                    r##"<text x="{x}" y="{}" text-anchor="middle" font-family="monospace" font-size="14" font-weight="700" fill="#241b13">{}</text>"##,
                    y + 5,
                    room_label(&node.room_type)
                );
                let _ = writeln!(
                    svg,
                    r##"<text x="{x}" y="{}" text-anchor="middle" font-family="monospace" font-size="10" fill="#3a2b1f">#{}</text>"##,
                    y + radius + 16,
                    node.id
                );
            }
        }

        let _ = writeln!(svg, "</svg>");
        svg
    }

    fn node_positions(
        &self,
        width: usize,
        height: usize,
        margin: usize,
        layer_gap: usize,
        column_gap: usize,
    ) -> HashMap<NodeId, (usize, usize)> {
        let mut positions = HashMap::new();
        let mut layers = self.layers.keys().copied().collect::<Vec<_>>();
        layers.sort();

        for layer in layers {
            let mut node_ids = self.layers[&layer].clone();
            node_ids.sort_by_key(|node_id| self.nodes[node_id].column);

            let layer_width = column_gap * node_ids.len().saturating_sub(1);
            let start_x = (width - layer_width) / 2;
            let y = height - margin - layer * layer_gap;

            for (index, node_id) in node_ids.into_iter().enumerate() {
                positions.insert(node_id, (start_x + index * column_gap, y));
            }
        }

        positions
    }

    fn connect_layer(&mut self, layer: usize) {
        let current_layer = self.layers[&layer].clone();
        let next_layer = self.layers[&(layer + 1)].clone();

        for (index, from) in current_layer.iter().copied().enumerate() {
            let first = next_layer[index % next_layer.len()];
            self.add_edge(from, first);

            if next_layer.len() > 1 && index % 2 == 0 {
                let second = next_layer[(index + 1) % next_layer.len()];
                self.add_edge(from, second);
            }
        }
    }

    fn ensure_every_non_root_node_has_parent(&mut self) {
        let max_layer = self.layers.keys().copied().max().unwrap_or(0);

        for layer in 1..=max_layer {
            let mut indegrees = self.indegrees();
            let current_layer = self.layers[&layer].clone();
            let previous_layer = self.layers[&(layer - 1)].clone();

            for (index, node_id) in current_layer.into_iter().enumerate() {
                if indegrees[&node_id] > 0 {
                    continue;
                }

                let parent = previous_layer[index % previous_layer.len()];
                self.add_edge(parent, node_id);
                indegrees.insert(node_id, 1);
            }
        }
    }

    fn apply_constraints(&mut self, constraints: &MapConstraints) {
        self.clear_constrained_room_types();
        self.assign_merchants(constraints.merchant_min, constraints.merchant_max);
    }

    fn clear_constrained_room_types(&mut self) {
        for node in self.nodes.values_mut() {
            if node.room_type == RoomType::Merchant {
                node.room_type = fallback_room_type_for(node.layer, node.column);
            }
        }
    }

    fn assign_merchants(&mut self, merchant_min: usize, merchant_max: usize) {
        let target = merchant_min.min(merchant_max);
        let mut candidates = self
            .nodes
            .values()
            .filter(|node| !matches!(node.room_type, RoomType::Start | RoomType::Boss))
            .map(|node| node.id)
            .collect::<Vec<_>>();

        candidates.sort_by_key(|node_id| {
            let node = &self.nodes[node_id];
            (node.layer, node.column)
        });

        let step = (candidates.len() / target.max(1)).max(1);
        let mut merchant_count = 0;

        for offset in 0..step {
            for index in (offset..candidates.len()).step_by(step) {
                if merchant_count >= target {
                    return;
                }

                let node_id = candidates[index];
                if self.can_be_merchant(node_id) {
                    self.nodes
                        .get_mut(&node_id)
                        .expect("node must exist")
                        .room_type = RoomType::Merchant;
                    merchant_count += 1;
                }
            }
        }

        assert!(
            merchant_count >= merchant_min && merchant_count <= merchant_max,
            "unable to assign merchant count inside configured range"
        );
    }

    fn can_be_merchant(&mut self, node_id: NodeId) -> bool {
        let original = self.nodes[&node_id].room_type.clone();
        self.nodes
            .get_mut(&node_id)
            .expect("node must exist")
            .room_type = RoomType::Merchant;
        let is_valid = !self.has_three_consecutive_merchants();
        self.nodes
            .get_mut(&node_id)
            .expect("node must exist")
            .room_type = original;

        is_valid
    }

    pub fn merchant_count(&self) -> usize {
        self.nodes
            .values()
            .filter(|node| node.room_type == RoomType::Merchant)
            .count()
    }

    pub fn has_three_consecutive_merchants(&self) -> bool {
        let Some(start) = self.nodes_at_layer(0).first().copied() else {
            return false;
        };

        self.has_three_consecutive_merchants_from(start, 0)
    }

    fn has_three_consecutive_merchants_from(&self, node_id: NodeId, merchant_run: usize) -> bool {
        let node = &self.nodes[&node_id];
        let next_merchant_run = if node.room_type == RoomType::Merchant {
            merchant_run + 1
        } else {
            0
        };

        if next_merchant_run >= 3 {
            return true;
        }

        node.next
            .iter()
            .any(|next_id| self.has_three_consecutive_merchants_from(*next_id, next_merchant_run))
    }
}

#[derive(Debug, Clone)]
struct MapConstraints {
    merchant_min: usize,
    merchant_max: usize,
    max_node_each_layer: usize,
}

impl MapConstraints {
    fn from_file(path: &str) -> Self {
        let text = fs::read_to_string(path).expect("failed to read map constraint TOML");
        let value: toml::Value =
            toml::from_str(&text).expect("failed to parse map constraint TOML");
        let range = value
            .get("merchant")
            .and_then(|merchant| merchant.get("num_range"))
            .and_then(|num_range| num_range.as_array())
            .expect("merchant.num_range must be an array");

        assert!(
            range.len() == 2,
            "merchant.num_range must contain [min, max]"
        );

        let merchant_min = range[0]
            .as_integer()
            .expect("merchant.num_range min must be an integer")
            as usize;
        let merchant_max = range[1]
            .as_integer()
            .expect("merchant.num_range max must be an integer")
            as usize;
        let max_node_each_layer = value
            .get("max_node_each_layer")
            .and_then(|max_node_each_layer| max_node_each_layer.as_integer())
            .expect("max_node_each_layer must be an integer")
            as usize;

        assert!(
            merchant_min <= merchant_max,
            "merchant.num_range min must be <= max"
        );
        assert!(
            max_node_each_layer > 0,
            "max_node_each_layer must be greater than 0"
        );

        Self {
            merchant_min,
            merchant_max,
            max_node_each_layer,
        }
    }
}

fn nodes_for_layer(layer: usize, max_nodes_per_layer: usize) -> usize {
    let width = 3 + (layer * 2 % max_nodes_per_layer);
    width.min(max_nodes_per_layer).max(1)
}

fn fallback_room_type_for(layer: usize, column: usize) -> RoomType {
    match (layer + column) % 5 {
        0 => RoomType::Enemy,
        1 => RoomType::Treasure,
        2 => RoomType::Rest,
        3 => RoomType::Enemy,
        _ => RoomType::Elite,
    }
}

fn room_label(room_type: &RoomType) -> &'static str {
    match room_type {
        RoomType::Start => "ST",
        RoomType::Unknown => "?",
        RoomType::Merchant => "$",
        RoomType::Treasure => "T",
        RoomType::Rest => "R",
        RoomType::Enemy => "E",
        RoomType::Elite => "EL",
        RoomType::Boss => "B",
    }
}

fn room_fill(room_type: &RoomType) -> &'static str {
    match room_type {
        RoomType::Start => "#8ebf7b",
        RoomType::Unknown => "#d9c28d",
        RoomType::Merchant => "#c9df8a",
        RoomType::Treasure => "#e8c65f",
        RoomType::Rest => "#8fc7a3",
        RoomType::Enemy => "#d99066",
        RoomType::Elite => "#cc6d5a",
        RoomType::Boss => "#7f4f4a",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_map_edges_only_point_forward() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");

        for node in map.nodes.values() {
            for next_id in &node.next {
                assert!(node.layer < map.nodes[next_id].layer);
            }
        }
    }

    #[test]
    fn generated_map_has_single_start_and_single_boss() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");

        let start_layer = map.nodes_at_layer(0);
        assert_eq!(start_layer.len(), 1);
        assert_eq!(map.nodes[&start_layer[0]].room_type, RoomType::Start);

        let boss_layer = map.nodes_at_layer(15);
        assert_eq!(boss_layer.len(), 1);
        assert_eq!(map.nodes[&boss_layer[0]].room_type, RoomType::Boss);
    }

    #[test]
    fn generated_map_before_boss_nodes_all_connect_to_boss() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");
        let boss = map.nodes_at_layer(15)[0];

        for node_id in map.nodes_at_layer(14) {
            assert!(map.nodes[node_id].next.contains(&boss));
        }
    }

    #[test]
    fn generated_map_start_connects_to_all_layer_one_nodes() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");
        let start = map.nodes_at_layer(0)[0];

        for node_id in map.nodes_at_layer(1) {
            assert!(map.nodes[&start].next.contains(node_id));
        }
    }

    #[test]
    fn generated_map_non_root_nodes_all_have_parent() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");
        let start = map.nodes_at_layer(0)[0];
        let indegrees = map.indegrees();

        for node_id in map.nodes.keys() {
            if *node_id != start {
                assert!(indegrees[node_id] > 0);
            }
        }
    }

    #[test]
    fn generated_map_respects_max_nodes_per_layer() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");

        for node_ids in map.layers.values() {
            assert!(node_ids.len() <= 6);
        }
    }

    #[test]
    fn generated_map_respects_merchant_count_range() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");
        let merchant_count = map.merchant_count();

        assert!((3..=5).contains(&merchant_count));
    }

    #[test]
    fn generated_map_avoids_three_merchants_in_same_path() {
        let map = RoadMap::generate_from_constraint_file(16, "src/dst_algo/map_constraint.toml");

        assert!(!map.has_three_consecutive_merchants());
    }
}
