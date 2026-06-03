use std::{collections::HashMap, env, fmt::Display, fs, str::FromStr, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tile {
    Empty,
    /// Can be destroyed and has to be destroyed.
    Zero,
    /// Can't be destroyed and doesn't have to be destroyed.
    One,
    /// Can be destroyed, but does not have to be destroyed.
    Optional,
    /// Can be destroyed. Does not have to be destroyed, but will make you lose if counter reaches zero.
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
            Tile::Zero | Tile::Locked(0) => true,
            Tile::Empty | Tile::One | Tile::Optional | Tile::SelfDestruct(_) | Tile::Locked(_) => false,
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

#[derive(Clone, PartialEq, Eq, Hash)]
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

    fn get(&self, col: usize, row: usize) -> Tile {
        self.tiles[col * self.rows + row]
    }

    fn set(&mut self, col: usize, row: usize, tile: Tile) {
        self.tiles[col * self.rows + row] = tile;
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
                write!(f, "{:3}", self.get(col, row).to_string())?;
            }
            if row != 0 {
                write!(f, "\n")?;
            }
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
                grid.set(column, row, column_tile.parse()?);
            }
        }

        Ok(grid)
    }
}

fn solve(initial_grid: Grid) -> Option<Vec<Grid>> {
    // Map from resulting state to previous state and corresponding removal
    let mut path = HashMap::<Grid, (Grid, Grid)>::new();
    // List of states first reached during this iteration
    let mut states = vec![initial_grid];

    loop {
        if states.is_empty() {
            return None;
        }

        let mut new_states = vec![];

        for state in &states {
            if is_solved(&state) {
                let mut current_state = state.clone();
                let mut solution = vec![];
                loop {
                    let Some((previous_state, removal)) = path.get(&current_state).cloned() else {
                        break;
                    };
                    solution.push(removal);
                    current_state = previous_state;
                }
                solution.reverse();
                return Some(solution);
            }

            for x in 0..state.columns {
                for y in 0..state.rows {
                    find_valid_removals(
                        state,
                        &mut state.clone(),
                        x,
                        y,
                        1,
                        &mut new_states,
                        &mut path,
                    );
                }
            }
        }

        states = new_states;
    }
}

fn find_valid_removals(
    original_grid: &Grid,
    grid: &mut Grid,
    x: usize,
    y: usize,
    count: usize,
    states: &mut Vec<Grid>,
    path: &mut HashMap<Grid, (Grid, Grid)>,
) {
    let original_tile = grid.get(x, y);
    if !original_tile.can_destroy() {
        return;
    }

    grid.set(x, y, Tile::Empty);

    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        // Assumption: Grid size is small enough that any underflow will result in values that are well outside the valid range.
        let nx = x.wrapping_add_signed(dx);
        let ny = y.wrapping_add_signed(dy);
        if nx < grid.columns && ny < grid.rows {
            find_valid_removals(original_grid, grid, nx, ny, count + 1, states, path);
        }
    }

    if count >= 2 {
        let mut new_grid = grid.clone();
        new_grid.update_step();
        if !is_failed(&new_grid) && !path.contains_key(&new_grid) {
            path.insert(new_grid.clone(), (original_grid.clone(), grid.clone()));
            states.push(new_grid);
        }
    }

    grid.set(x, y, original_tile);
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

fn read_level(path: &str) -> (u32, Grid) {
    let level_string = fs::read_to_string(path).unwrap();
    let (optimal_steps_string, grid_string) = level_string.split_once("\n").unwrap();
    let optimal_steps = optimal_steps_string.parse().unwrap();
    let grid = grid_string.parse().unwrap();
    (optimal_steps, grid)
}

#[allow(unused_variables)]
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() != 1 {
        panic!("expected 1 argument, got {}", args.len());
    }

    let (optimal_steps, grid) = read_level(&args[0]);

    let start = Instant::now();
    let solution = solve(grid).expect("failed to solve");
    let duration = start.elapsed();

    println!("Solved in {}/{} steps", solution.len(), optimal_steps);
    println!("Time: {:?}", duration);

    for step in solution {
        println!("--------------------");
        println!("{}", step);
    }
}
