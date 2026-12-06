use std::collections::HashMap;

use piston_window::graphics::clear;
use piston_window::*;

use crate::controls;
use crate::direction::Direction;
use crate::drawable::Drawable;
use crate::entity::{self, Entity};
use crate::network::{Command, NetworkHandle};
use crate::spawn::{self, World};

/// Nombre de ticks entre deux `LIST` au serveur — `Interpolation` lisse le
/// mouvement des autres joueurs entre deux réponses, donc pas besoin de les relire à chaque frame.
const LIST_POLL_INTERVAL: u32 = 10;

/// Boucle principale : touches → simulation → réseau (non bloquant, voir `network::spawn`) → dessin.
pub fn run(
    window: &mut PistonWindow,
    world: &mut World,
    bindings: &HashMap<Key, Direction>,
    bounds: (f64, f64),
    network: &NetworkHandle,
) {
    let mut frame: u32 = 0;
    let mut connected = true;

    while let Some(event) = window.next() {
        if let Some(Button::Keyboard(key)) = event.press_args() {
            handle_key(key, true, bindings, &mut world.entities);
        }

        if let Some(Button::Keyboard(key)) = event.release_args() {
            handle_key(key, false, bindings, &mut world.entities);
        }

        if let Some(update) = event.update_args() {
            if connected {
                connected = spawn::apply_network_events(&network.events, world);
                if !connected {
                    window.set_title("Squares - connexion au serveur perdue".to_string());
                }
            }

            // D'abord les entités distantes, pour que la collision locale les
            // voie à leur position affichée cette frame, pas leur dernière position réseau.
            spawn::advance_remote_entities(world, 1.0 / LIST_POLL_INTERVAL as f64);

            let moved = entity::simulate_local(&mut world.entities, bounds, update.dt);

            if connected {
                if let Some(position) = moved {
                    // Prédiction locale immédiate ; le serveur confirmera ou corrigera via un futur `NetEvent::Moved`.
                    let _ = network.commands.send(Command::Move(position));
                }

                frame += 1;
                if frame.is_multiple_of(LIST_POLL_INTERVAL) {
                    let _ = network.commands.send(Command::RequestList);
                }
            }
        }

        draw(window, &event, &world.entities);
    }
}

/// Dessine la scène : fond uni, puis chaque entité à sa position actuelle.
fn draw(window: &mut PistonWindow, event: &Event, entities: &[Entity]) {
    window.draw_2d(event, |context, graphics, _device| {
        clear([0.1, 0.1, 0.12, 1.0], graphics);
        for entity in entities {
            entity
                .shape()
                .draw(entity.position(), entity.color, context.transform, graphics);
        }
    });
}

/// Répercute un appui (`pressed = true`) ou un relâchement (`pressed =
/// false`) de `key` sur notre carré local (`entities[0]`), via
/// `controls::resolve`.
fn handle_key(
    key: Key,
    pressed: bool,
    bindings: &HashMap<Key, Direction>,
    entities: &mut [Entity],
) {
    if let Some(direction) = controls::resolve(key, bindings) {
        entities[0].set_moving(direction, pressed);
    }
}
