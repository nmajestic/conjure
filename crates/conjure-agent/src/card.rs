use conjure_core::{StyleCard, StyleCardRequest};
use conjure_inference::Message;

use crate::r#gen::{GenEvent, GenOpts, chat_opts, emit, parse_json};
use crate::prompt::{card_system_prompt, card_user_prompt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardGenResult {
    pub style_card: StyleCard,
    pub repairs_used: u32,
}

pub async fn generate_card(
    backend: &conjure_inference::Backend,
    request: &StyleCardRequest,
    opts: &GenOpts,
) -> Result<CardGenResult, String> {
    request.validate()?;

    let mut messages = vec![
        Message::system(card_system_prompt(request)),
        Message::user(card_user_prompt(request)),
    ];
    let c_opts = chat_opts(opts);
    let mut last_err = String::from("no response");

    for attempt in 0..=opts.max_repairs {
        if attempt > 0 {
            emit(opts, GenEvent::RepairTurn { turn: attempt });
        }
        emit(opts, GenEvent::ModelCall);
        let reply = backend.chat_with_opts(&messages, &c_opts).await?;

        let card = match parse_json::<StyleCard>(&reply) {
            Ok(card) => card,
            Err(err) => {
                last_err = err.clone();
                messages.push(Message::assistant(reply));
                messages.push(Message::user(format!(
                    "that reply was not valid StyleCard JSON: {err}. Respond again with ONLY the JSON object."
                )));
                continue;
            }
        };

        emit(opts, GenEvent::SpecParsed);

        match validate_card_against_request(&card, request) {
            Ok(()) => {
                emit(opts, GenEvent::Passed);
                return Ok(CardGenResult {
                    style_card: card,
                    repairs_used: attempt,
                });
            }
            Err(err) => {
                emit(opts, GenEvent::VerifyFailed { errors: 1 });
                emit(
                    opts,
                    GenEvent::VerifyDiagnostic {
                        message: err.clone(),
                    },
                );
                last_err = err.clone();
                messages.push(Message::assistant(reply));
                messages.push(Message::user(format!(
                    "style card validation failed: {err}. Respond again with ONLY a corrected StyleCard JSON object."
                )));
            }
        }
    }

    Err(format!(
        "style card generation failed after {} repair turn(s): {last_err}",
        opts.max_repairs
    ))
}

fn validate_card_against_request(
    card: &StyleCard,
    request: &StyleCardRequest,
) -> Result<(), String> {
    card.validate()?;
    if let Some(expected) = request.palette_size
        && card.palette.len() != expected
    {
        return Err(format!(
            "expected palette_size {expected}, found {}",
            card.palette.len()
        ));
    }
    if let Some(expected) = request.tile_size
        && card.grid.tile_size != expected
    {
        return Err(format!(
            "expected tile_size {}x{}, found {}x{}",
            expected.w, expected.h, card.grid.tile_size.w, card.grid.tile_size.h
        ));
    }
    Ok(())
}
