use std::fmt::Debug;

pub(in crate::play) mod board;
pub(in crate::play) mod constants;
mod error;
pub mod key;
pub mod r#move;
pub mod move_gen;
pub(in crate::play) mod position;
pub(in crate::play) mod types;
mod utils;

use error::FENParsingError;

use self::position::Position;

const SEARCH_HISTORY_RESERVE: usize = 255;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct UndoState {
    en_passant: Option<types::Square>,
    castling_permissions: types::CastlingRights,
    fifty_move_counter: u8,
    position_key: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GameState {
    pub position: Position,
    pub fifty_move_counter: u8,
    pub ply: u8,
    pub position_key: u64,
    history: Vec<UndoState>,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            position: Position::default(),
            fifty_move_counter: 0,
            ply: 0,
            position_key: Default::default(),
            history: Vec::with_capacity(SEARCH_HISTORY_RESERVE),
        }
    }
}

impl GameState {
    
    pub fn reserve_search_history(&mut self) {
        self.history.reserve(SEARCH_HISTORY_RESERVE);
    }

    pub fn print_board(&self) {
        print!("{:?}", self.position.board)
    }

    pub fn from_fen(fen: impl ToString) -> Result<GameState, FENParsingError> {
        let mut state = GameState::default();

        let n_fields = 6;
        let fen_str = fen.to_string();
        let field_count = fen_str.split(' ').count();
        if field_count != n_fields {
            return Err(FENParsingError::new(format!(
                "Incorrect number of fields to parse position. Expected {}, got {}",
                n_fields, field_count
            )));
        }
        let fields: Vec<String> = fen_str.split(' ').map(|s| s.to_string()).collect();

        // board
        state.position = Position::from_fields(fields[..4].to_vec())?;

        // TODO: parse plys + move clocks

        Ok(state)
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn test_game_state_from_fen() {
        let start_state = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let parsed_state = GameState::from_fen(start_state).unwrap();
        assert_eq!(parsed_state, GameState::default());
    }
}
