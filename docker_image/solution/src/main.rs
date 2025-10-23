mod game_state;
mod strategy;

use game_state::{Cell, GameState, preprocess_piece};
use std::io::{self, BufRead, Write};

fn parse_player_line(line: &str) -> Option<u8> {
    if line.starts_with("$$$") && line.contains(" p") {
        if line.contains(" p1 ") {
            return Some(1);
        } else if line.contains(" p2 ") {
            return Some(2);
        }
    }
    None
}

fn parse_field_header(line: &str) -> Option<(usize, usize)> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3 && parts[0] == "Anfield" {
        let width = parts[1].parse::<usize>().ok()?;
        let height = parts[2].trim_end_matches(':').parse::<usize>().ok()?;
        return Some((height, width));
    }
    None
}

fn parse_piece_header(line: &str) -> Option<(usize, usize)> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3 && parts[0] == "Piece" {
        let width = parts[1].parse::<usize>().ok()?;
        let height = parts[2].trim_end_matches(':').parse::<usize>().ok()?;
        return Some((height, width));
    }
    None
}

fn parse_field_row(line: &str, player_num: u8) -> Option<Vec<Cell>> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }

    let row_data = parts[1];
    let mut cells = Vec::new();

    for ch in row_data.chars() {
        let cell = match ch {
            '.' => Cell::Empty,
            '@' => {
                if player_num == 1 {
                    Cell::MyLast
                } else {
                    Cell::OpponentLast
                }
            }
            'a' => {
                if player_num == 1 {
                    Cell::MyPiece
                } else {
                    Cell::OpponentPiece
                }
            }
            '$' => {
                if player_num == 2 {
                    Cell::MyLast
                } else {
                    Cell::OpponentLast
                }
            }
            's' => {
                if player_num == 2 {
                    Cell::MyPiece
                } else {
                    Cell::OpponentPiece
                }
            }
            _ => Cell::Empty,
        };
        cells.push(cell);
    }

    Some(cells)
}

fn parse_piece_row(line: &str) -> Option<Vec<bool>> {
    let mut cells = Vec::new();
    for ch in line.chars() {
        match ch {
            '.' => cells.push(false),
            'O' | '*' | '#' => cells.push(true),
            _ => {}
        }
    }
    if cells.is_empty() {
        None
    } else {
        Some(cells)
    }
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();

    let player_num = if let Some(Ok(line)) = lines.next() {
        if let Some(num) = parse_player_line(&line) {
            num
        } else {
            eprintln!("Failed to parse player number");
            println!("0 0");
            io::stdout().flush().unwrap();
            return;
        }
    } else {
        return;
    };

    loop {
        let (field_height, _field_width) = if let Some(Ok(line)) = lines.next() {
            if let Some(dims) = parse_field_header(&line) {
                dims
            } else {
                eprintln!("Failed to parse field header");
                println!("0 0");
                return;
            }
        } else {
            return;
        };

        if let Some(Ok(_)) = lines.next() {
            // Skip column numbers
        } else {
            eprintln!("Unexpected end of input after field header");
            println!("0 0");
            return;
        }

        let mut field = Vec::new();
        for _ in 0..field_height {
            if let Some(Ok(line)) = lines.next() {
                if let Some(row) = parse_field_row(&line, player_num) {
                    field.push(row);
                } else {
                    eprintln!("Failed to parse field row");
                    println!("0 0");
                    io::stdout().flush().unwrap();
                    return;
                }
            } else {
                eprintln!("Unexpected end of input while reading field");
                println!("0 0");
                io::stdout().flush().unwrap();
                return;
            }
        }

        let (piece_height, piece_width) = if let Some(Ok(line)) = lines.next() {
            if let Some(dims) = parse_piece_header(&line) {
                dims
            } else {
                eprintln!("Failed to parse piece header");
                println!("0 0");
                return;
            }
        } else {
            return;
        };

        let mut piece_shape = Vec::new();
        for _ in 0..piece_height {
            if let Some(Ok(line)) = lines.next() {
                if let Some(row) = parse_piece_row(&line) {
                    piece_shape.push(row);
                } else {
                    eprintln!("Failed to parse piece row");
                    println!("0 0");
                    return;
                }
            } else {
                eprintln!("Unexpected end of input while reading piece");
                println!("0 0");
                return;
            }
        }

        let game_state = GameState::new(player_num, field);
        let piece = preprocess_piece(piece_shape, piece_height, piece_width);

        if let Some((row, col)) = game_state.find_best_position(&piece) {
            println!("{} {}", col, row);
            io::stdout().flush().unwrap();
        } else {
            println!("0 0");
            io::stdout().flush().unwrap();
        }
    }
}
