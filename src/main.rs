#![allow(dead_code)]

use std::{collections::HashSet, fmt::Display, str::FromStr};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tile {
    Empty,
    /// Can be destroyed and has to be destroyed.
    Zero,
    /// Can't be destroyed and doesn't have to be destroyed.
    One,
    /// Can be destroyed, but does not have to be destroyed.
    Optional,
    /// Can be destroyed and has to be destroyed before counter reaches zero.
    SelfDestruct(u8),
    /// Can be destroyed after the counter reaches zero. Has to be destroyed iff counter has reached zero.
    Locked(u8),
}

impl Tile {
    #[inline(always)]
    fn can_destroy(self) -> bool {
        match self {
            Tile::Zero | Tile::Optional | Tile::SelfDestruct(_) | Tile::Locked(0) => true,
            Tile::Empty | Tile::One | Tile::Locked(_) => false,
        }
    }

    #[inline(always)]
    fn must_destroy(self) -> bool {
        match self {
            Tile::Zero | Tile::SelfDestruct(_) | Tile::Locked(0) => true,
            Tile::Empty | Tile::One | Tile::Optional | Tile::Locked(_) => false,
        }
    }
}

impl Display for Tile {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Tile::Empty => Ok(()),
            Tile::Zero => write!(f, "0"),
            Tile::One => write!(f, "1"),
            Tile::Optional => write!(f, "O"),
            Tile::SelfDestruct(counter) => write!(f, "S{}", counter),
            Tile::Locked(counter) => write!(f, "L{}", counter),
        }
    }
}

impl FromStr for Tile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();

        match s {
            "" => Ok(Tile::Empty),
            "0" => Ok(Tile::Zero),
            "1" => Ok(Tile::One),
            "O" => Ok(Tile::Optional),
            _ if s.starts_with("S") => Ok(Tile::SelfDestruct(
                s[1..]
                    .parse()
                    .map_err(|_| format!("failed to parse counter: {}", s))?,
            )),
            _ if s.starts_with("L") => Ok(Tile::Locked(
                s[1..]
                    .parse()
                    .map_err(|_| format!("failed to parse counter: {}", s))?,
            )),
            _ => Err(format!("unknown tile: {}", s)),
        }
    }
}

#[derive(Clone)]
struct Grid {
    columns: usize,
    rows: usize,
    tiles: Vec<Tile>,
}

impl Grid {
    fn new_empty(columns: usize, rows: usize) -> Self {
        Self {
            columns,
            rows,
            tiles: vec![Tile::Empty; columns * rows],
        }
    }

    fn tile(&self, col: usize, row: usize) -> Tile {
        self.tiles[col * self.rows + row]
    }

    fn set_tile(&mut self, col: usize, row: usize, tile: Tile) {
        self.tiles[col * self.rows + row] = tile
    }

    /// Run updates between steps (apply gravity, increment/decrement counters of tiles)
    fn update_step(&mut self) {
        for column in self.tiles.chunks_exact_mut(self.rows) {
            // TODO: This may be suboptimal because it updates every tile even if it is not moved
            let mut read_index = 0;
            let mut write_index = 0;
            while read_index < self.rows {
                if column[read_index] != Tile::Empty {
                    column[write_index] = column[read_index];
                    write_index += 1;
                }
                read_index += 1
            }
            while write_index < self.rows {
                column[write_index] = Tile::Empty;
                write_index += 1;
            }
        }

        for tile in self.tiles.iter_mut() {
            *tile = match *tile {
                Tile::Locked(counter) => Tile::Locked(counter.saturating_sub(1)),
                Tile::SelfDestruct(counter) => Tile::SelfDestruct(counter.saturating_sub(1)),
                tile => tile,
            }
        }
    }
}

impl Display for Grid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for row in (0..self.rows).rev() {
            for col in 0..self.columns {
                if col != 0 {
                    write!(f, " ")?;
                }
                write!(f, "{:3}", self.tile(col, row).to_string())?;
            }
            write!(f, "\n")?;
        }
        Ok(())
    }
}

impl FromStr for Grid {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();

        let row_vecs: Vec<Vec<_>> = s
            .lines()
            .map(|l| l.split(' ').filter(|t| !t.is_empty()).collect())
            .collect();
        let columns = row_vecs.iter().map(|r| r.len()).max().unwrap_or(0);
        let rows = row_vecs.len();

        let mut grid = Grid::new_empty(columns, rows);

        for (row, row_vec) in row_vecs.iter().rev().enumerate() {
            for (column, column_tile) in row_vec.iter().enumerate() {
                grid.set_tile(column, row, column_tile.parse()?);
            }
        }

        Ok(grid)
    }
}

struct Solver {
    visited_states: HashSet<Grid>,
    trace: Vec<Grid>,
}

fn solve(grid: Grid) -> Option<Vec<Grid>> {
    let mut solver = Solver {
        visited_states: HashSet::new(),
        trace: Vec::new(),
    };

    if solver.solve(grid) {
        Some(solver.trace)
    } else {
        None
    }
}

impl Solver {
    /// Solve recursively starting from given state.
    #[must_use]
    fn solve(&mut self, mut grid: Grid) -> bool {
        if is_solved(&grid) {
            return true;
        }
        if is_failed(&grid) {
            return false;
        }

        grid.update_step();

        for x in 0..grid.columns {
            for y in 0..grid.rows {
                if self.try_valid_removals(&mut grid, x, y, 1) {
                    return true;
                }
            }
        }

        return false;
    }

    /// Try to solve recursively using all valid removals starting from given location.
    #[must_use]
    fn try_valid_removals(&mut self, grid: &mut Grid, x: usize, y: usize, count: usize) -> bool {
        let original_tile = grid.tile(x, y);
        if !original_tile.can_destroy() {
            return false;
        }

        grid.set_tile(x, y, Tile::Empty);

        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            // Assumption: Grid size is small enough that any underflow will result in values that are well outside the valid range.
            let nx = x.wrapping_add_signed(dx);
            let ny = y.wrapping_add_signed(dy);
            if nx < grid.columns && ny < grid.rows {
                if self.try_valid_removals(grid, nx, ny, count + 1) {
                    return true;
                }
            }
        }

        if count >= 2 {
            // Perform a removal and try to solve recursively from the resulting state.
            self.trace.push(grid.clone());
            if self.solve(grid.clone()) {
                return true;
            }
            self.trace.pop();
        }

        grid.set_tile(x, y, original_tile);

        return false;
    }
}

/// Check if solving is has failed. Note that in addition to this check, solving can fail by running out of valid moves.
fn is_failed(grid: &Grid) -> bool {
    for tile in grid.tiles.iter() {
        if *tile == Tile::SelfDestruct(0) {
            return true;
        }
    }
    return false;
}

/// Check if solving has succeeded.
fn is_solved(grid: &Grid) -> bool {
    for tile in grid.tiles.iter() {
        if tile.must_destroy() {
            return false;
        }
    }
    return true;
}

#[allow(unused_variables)]
fn main() {
    let hard1: Grid = "0 1 1 0 1 0
0 0 1 1 0 1
0 1 1 0 0 0
1 0 0 1 0 0
0 0 0 S2 0 1"
        .parse()
        .unwrap();

    let hard2: Grid = "1 1 1 1 0
0 S2 0 0 1
0 1 1 1 0
0 0 S1 O 0
1 1 0 S1 1"
        .parse()
        .unwrap();

    let hard15: Grid = "S1 1 0 0 1 0
S1 L2 1 1 1 0
0 1 0 0 1 1
1 1 0 1 0 O
0 0 0 0 1 0"
        .parse()
        .unwrap();

    let solution = solve(hard15).expect("failed to solve");

    println!("Solved in {} steps", solution.len());

    for step in solution {
        println!("\n{}", step);
    }
}
