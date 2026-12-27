//! Path finding on the six walk spots (A..F) of the island.
//!
//! The original enumerates every simple path from the start node to the
//! destination using the `walkMatrix` graph and then picks one at random;
//! that is what makes Johnny take different routes between two places.
//! Ported from `calcpath.c`.

use crate::data::calcpath_data::{can_walk, NUM_OF_NODES, UNDEF_NODE};
use crate::utils::Rng;

const MAX_PATH_LEN: usize = 8;

#[derive(Clone, Copy)]
struct NodeState {
    marked: bool,
    from_node: i32,
}

fn recurse(
    paths: &mut Vec<[i32; MAX_PATH_LEN]>,
    states: &mut [NodeState],
    prev: i32,
    cur: i32,
    dst: i32,
    path_len: usize,
) {
    if cur == dst {
        // One possible path found: walk the `from_node` links back.
        let mut path = [UNDEF_NODE; MAX_PATH_LEN];
        let mut node = cur;

        for i in (0..path_len).rev() {
            path[i] = node;
            node = states[node as usize].from_node;
        }

        paths.push(path);
        return;
    }

    // Recurse into every node reachable from here.
    for next in 0..NUM_OF_NODES {
        if can_walk(prev as usize, cur as usize, next) && !states[next].marked {
            states[next].marked = true;
            states[next].from_node = cur;
            recurse(paths, states, cur, next as i32, dst, path_len + 1);
            states[next].marked = false;
        }
    }
}

/// Returns the list of spots to walk through, starting at `from_node` and
/// ending with `UNDEF_NODE`.
pub fn calc_path(rng: &mut Rng, from_node: i32, to_node: i32) -> Vec<i32> {
    // Note: certainly not the exact algorithm of the original, but the best
    // fit for the observed behaviour.
    let mut states = [NodeState {
        marked: false,
        from_node: 0,
    }; NUM_OF_NODES];
    let mut paths: Vec<[i32; MAX_PATH_LEN]> = Vec::new();

    for state in states.iter_mut() {
        state.marked = false;
        state.from_node = 0;
    }

    states[from_node as usize].marked = true;
    states[from_node as usize].from_node = UNDEF_NODE;

    recurse(&mut paths, &mut states, UNDEF_NODE, from_node, to_node, 1);

    if crate::utils::debug_mode() {
        print!(
            "\n +-- CALCULATE PATH --\n |\n |  . walking from {} to {}:\n",
            letter(from_node),
            letter(to_node)
        );
        print!(" |  . possible paths: ");
        for path in paths.iter() {
            print!(" ");
            for node in path.iter().take_while(|&&node| node != UNDEF_NODE) {
                print!("{}", letter(*node));
            }
        }
        println!();
    }

    if paths.is_empty() {
        // No route: stand still.
        return vec![from_node, UNDEF_NODE];
    }

    let chosen = &paths[rng.below(paths.len())];

    if crate::utils::debug_mode() {
        print!(" |  . chosen path: ");
        for node in chosen.iter().take_while(|&&node| node != UNDEF_NODE) {
            print!("{}", letter(*node));
        }
        println!("\n +--------------------\n");
    }

    chosen
        .iter()
        .copied()
        .take_while(|&node| node != UNDEF_NODE)
        .collect()
}

fn letter(node: i32) -> char {
    (b'A' + node as u8) as char
}
