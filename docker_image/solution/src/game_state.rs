use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cell {
    Empty,
    MyPiece,
    MyLast,
    OpponentPiece,
    OpponentLast,
}

#[derive(Debug)]
pub struct GameState {
    pub player_num: u8,
    pub field: Vec<Vec<Cell>>,
    pub field_height: usize,
    pub field_width: usize,
    pub dist_me: Vec<Vec<i16>>,
    pub dist_opp: Vec<Vec<i16>>,
    pub center_heat: Vec<Vec<i32>>,
    pub voronoi: Vec<Vec<i8>>,
    pub toward_heat: Vec<Vec<i32>>,
    pub geodesic_toward_heat: Vec<Vec<i32>>,
    pub empty_neighbor_count: Vec<Vec<u8>>,
    pub my_centroid: (i32, i32),
    pub opp_centroid: (i32, i32),
}

#[derive(Debug, Clone)]
pub struct Piece {
    pub shape: Vec<Vec<bool>>,
    pub height: usize,
    pub width: usize,
    pub ones: Vec<(i32, i32)>,
    pub min_row: usize,
    pub min_col: usize,
    pub max_row: usize,
    pub max_col: usize,
}

impl GameState {
    pub fn new(player_num: u8, field: Vec<Vec<Cell>>) -> Self {
        let field_height = field.len();
        let field_width = if field_height > 0 { field[0].len() } else { 0 };
        
        let mut state = GameState {
            player_num,
            field,
            field_height,
            field_width,
            dist_me: vec![vec![i16::MAX; field_width]; field_height],
            dist_opp: vec![vec![i16::MAX; field_width]; field_height],
            center_heat: vec![vec![0; field_width]; field_height],
            voronoi: vec![vec![0; field_width]; field_height],
            toward_heat: vec![vec![0; field_width]; field_height],
            geodesic_toward_heat: vec![vec![0; field_width]; field_height],
            empty_neighbor_count: vec![vec![0; field_width]; field_height],
            my_centroid: (0, 0),
            opp_centroid: (0, 0),
        };
        
        state.precompute_distance_maps();
        state.precompute_center_heat();
        state.compute_centroids();
        state.build_voronoi();
        state.build_toward_heat();
        state.build_geodesic_toward_heat();
        state.build_empty_neighbor_count();
        state
    }
    
    pub fn is_my_cell(&self, cell: Cell) -> bool {
        matches!(cell, Cell::MyPiece | Cell::MyLast)
    }
    
    pub fn is_opponent_cell(&self, cell: Cell) -> bool {
        matches!(cell, Cell::OpponentPiece | Cell::OpponentLast)
    }
    
    fn precompute_distance_maps(&mut self) {
        let mut queue = VecDeque::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    self.dist_me[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if self.field[nr][nc] == Cell::Empty && self.dist_me[nr][nc] > dist + 1 {
                        self.dist_me[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
        
        queue.clear();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(self.field[r][c]) {
                    self.dist_opp[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if self.field[nr][nc] == Cell::Empty && self.dist_opp[nr][nc] > dist + 1 {
                        self.dist_opp[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
    }
    
    pub fn build_dist_maps_on(&self, buffer: &[Vec<Cell>], buffer_dist_me: &mut [Vec<i16>], buffer_dist_opp: &mut [Vec<i16>]) {
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                buffer_dist_me[r][c] = i16::MAX;
                buffer_dist_opp[r][c] = i16::MAX;
            }
        }
        
        let mut queue = VecDeque::new();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(buffer[r][c]) {
                    buffer_dist_me[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if buffer[nr][nc] == Cell::Empty && buffer_dist_me[nr][nc] > dist + 1 {
                        buffer_dist_me[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
        
        queue.clear();
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_opponent_cell(buffer[r][c]) {
                    buffer_dist_opp[r][c] = 0;
                    queue.push_back((r, c, 0i16));
                }
            }
        }
        
        while let Some((r, c, dist)) = queue.pop_front() {
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if buffer[nr][nc] == Cell::Empty && buffer_dist_opp[nr][nc] > dist + 1 {
                        buffer_dist_opp[nr][nc] = dist + 1;
                        queue.push_back((nr, nc, dist + 1));
                    }
                }
            }
        }
    }
    
    fn precompute_center_heat(&mut self) {
        let center_r = self.field_height / 2;
        let center_c = self.field_width / 2;
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                let dr = (r as i32 - center_r as i32).abs();
                let dc = (c as i32 - center_c as i32).abs();
                self.center_heat[r][c] = -(dr + dc);
            }
        }
    }
    
    fn compute_centroids(&mut self) {
        let mut my_sum_r = 0i32;
        let mut my_sum_c = 0i32;
        let mut my_count = 0i32;
        let mut opp_sum_r = 0i32;
        let mut opp_sum_c = 0i32;
        let mut opp_count = 0i32;
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.is_my_cell(self.field[r][c]) {
                    my_sum_r += r as i32;
                    my_sum_c += c as i32;
                    my_count += 1;
                } else if self.is_opponent_cell(self.field[r][c]) {
                    opp_sum_r += r as i32;
                    opp_sum_c += c as i32;
                    opp_count += 1;
                }
            }
        }
        
        self.my_centroid = if my_count > 0 {
            (my_sum_r / my_count, my_sum_c / my_count)
        } else {
            (0, 0)
        };
        
        self.opp_centroid = if opp_count > 0 {
            (opp_sum_r / opp_count, opp_sum_c / opp_count)
        } else {
            (0, 0)
        };
    }
    
    fn build_voronoi(&mut self) {
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.field[r][c] == Cell::Empty {
                    let d_me = self.dist_me[r][c];
                    let d_opp = self.dist_opp[r][c];
                    
                    self.voronoi[r][c] = if d_me < d_opp {
                        1
                    } else if d_opp < d_me {
                        -1
                    } else {
                        0
                    };
                }
            }
        }
    }
    
    fn build_toward_heat(&mut self) {
        let opp_r = self.opp_centroid.0;
        let opp_c = self.opp_centroid.1;
        
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                let dr = (r as i32 - opp_r).abs();
                let dc = (c as i32 - opp_c).abs();
                self.toward_heat[r][c] = -(dr + dc);
            }
        }
    }
    
    fn build_geodesic_toward_heat(&mut self) {
        let opp_r = self.opp_centroid.0 as usize;
        let opp_c = self.opp_centroid.1 as usize;
        
        if opp_r >= self.field_height || opp_c >= self.field_width {
            return;
        }
        
        let corridor = 3;
        let my_r = self.my_centroid.0 as usize;
        let my_c = self.my_centroid.1 as usize;
        
        if my_r >= self.field_height || my_c >= self.field_width {
            return;
        }
        
        let mut visited = vec![vec![false; self.field_width]; self.field_height];
        let mut queue = VecDeque::new();
        queue.push_back((my_r, my_c, 0i32));
        visited[my_r][my_c] = true;
        
        while let Some((r, c, dist)) = queue.pop_front() {
            self.geodesic_toward_heat[r][c] = -dist;
            
            if r == opp_r && c == opp_c {
                break;
            }
            
            for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nr = r as i32 + dr;
                let nc = c as i32 + dc;
                
                if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                    let nr = nr as usize;
                    let nc = nc as usize;
                    
                    if !visited[nr][nc] && self.field[nr][nc] == Cell::Empty {
                        let ideal_r = my_r as i32 + ((opp_r as i32 - my_r as i32) * (dist + 1)) / (self.field_height as i32 + self.field_width as i32);
                        let ideal_c = my_c as i32 + ((opp_c as i32 - my_c as i32) * (dist + 1)) / (self.field_height as i32 + self.field_width as i32);
                        
                        let deviation = ((nr as i32 - ideal_r).abs() + (nc as i32 - ideal_c).abs()) as usize;
                        
                        if deviation <= corridor {
                            visited[nr][nc] = true;
                            queue.push_back((nr, nc, dist + 1));
                        }
                    }
                }
            }
        }
    }
    
    fn build_empty_neighbor_count(&mut self) {
        for r in 0..self.field_height {
            for c in 0..self.field_width {
                if self.field[r][c] == Cell::Empty {
                    let mut count = 0u8;
                    for &(dr, dc) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        
                        if nr >= 0 && nc >= 0 && nr < self.field_height as i32 && nc < self.field_width as i32 {
                            if self.field[nr as usize][nc as usize] == Cell::Empty {
                                count += 1;
                            }
                        }
                    }
                    self.empty_neighbor_count[r][c] = count;
                }
            }
        }
    }
}

pub fn preprocess_piece(shape: Vec<Vec<bool>>, height: usize, width: usize) -> Piece {
    let mut ones = Vec::new();
    let mut min_row = height;
    let mut min_col = width;
    let mut max_row = 0;
    let mut max_col = 0;
    
    for r in 0..height {
        for c in 0..width {
            if shape[r][c] {
                ones.push((r as i32, c as i32));
                min_row = min_row.min(r);
                min_col = min_col.min(c);
                max_row = max_row.max(r);
                max_col = max_col.max(c);
            }
        }
    }
    
    Piece {
        shape,
        height,
        width,
        ones,
        min_row,
        min_col,
        max_row,
        max_col,
    }
}
