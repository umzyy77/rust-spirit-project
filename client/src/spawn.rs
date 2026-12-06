use std::sync::mpsc::{Receiver, TryRecvError};

use crate::entity::{Color, Entity};
use crate::interpolation::Interpolation;
use crate::network::NetEvent;
use crate::shapes::Rect;
use common::{Position, SIZE};

/// Notre carré, vu de notre propre écran.
const LOCAL_COLOR: Color = [0.25, 0.55, 0.90, 1.0]; // bleu
/// N'importe quel autre joueur, vu de notre propre écran.
const REMOTE_COLOR: Color = [0.90, 0.25, 0.25, 1.0]; // rouge

/// Les entités réseau et leur état, toujours manipulés ensemble (`ids[i]` et
/// `interpolations[i]` correspondent à `entities[i]`). L'indice `0` est
/// toujours notre propre carré, celui que les touches contrôlent.
pub struct World {
    pub entities: Vec<Entity>,
    pub ids: Vec<usize>,
    pub interpolations: Vec<Interpolation>,
}

/// Construit le monde connu à la connexion : notre carré (`local_id`)
/// en premier (indice `0`), puis les autres.
pub fn build_networked_entities(local_id: usize, squares: &[(usize, Position)]) -> World {
    let ordered = squares
        .iter()
        .filter(|&&(id, _)| id == local_id)
        .chain(squares.iter().filter(|&&(id, _)| id != local_id));

    let mut world = World {
        entities: Vec::with_capacity(squares.len()),
        ids: Vec::with_capacity(squares.len()),
        interpolations: Vec::with_capacity(squares.len()),
    };

    for &(id, position) in ordered {
        let shape = Box::new(Rect { width: SIZE, height: SIZE });
        let color = if id == local_id { LOCAL_COLOR } else { REMOTE_COLOR };
        world.entities.push(Entity::new(position.x(), position.y(), shape, color));
        world.ids.push(id);
        world.interpolations.push(Interpolation::at(position));
    }

    world
}

/// Met à jour le monde à partir d'une réponse `LIST` : un id déjà connu
/// reçoit une nouvelle cible (`Interpolation::retarget`), un id inconnu
/// devient une nouvelle entité. Ne touche jamais l'entité à l'indice `0`
/// (notre carré) : on reste seul autorité sur notre propre position.
pub fn sync_with_server(world: &mut World, squares: &[(usize, Position)]) {
    let local_id = world.ids[0];

    for &(id, position) in squares {
        if id == local_id {
            continue;
        }

        match world.ids.iter().position(|&existing| existing == id) {
            Some(index) => world.interpolations[index].retarget(position),
            None => {
                let shape = Box::new(Rect { width: SIZE, height: SIZE });
                world.entities.push(Entity::new(position.x(), position.y(), shape, REMOTE_COLOR));
                world.ids.push(id);
                world.interpolations.push(Interpolation::at(position));
            }
        }
    }
}

/// Applique les `NetEvent` déjà arrivés. Renvoie `false` si le thread réseau
/// a disparu (connexion perdue) : on arrête alors de le solliciter pour le
/// reste de la partie, plutôt que de continuer comme si de rien n'était.
pub fn apply_network_events(events: &Receiver<NetEvent>, world: &mut World) -> bool {
    loop {
        match events.try_recv() {
            Ok(NetEvent::Moved(position)) => world.entities[0].set_position(position),
            Ok(NetEvent::List(squares)) => sync_with_server(world, &squares),
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                eprintln!("Connexion au serveur perdue : on continue hors-ligne.");
                return false;
            }
        }
    }
}

/// Avance l'interpolation des entités distantes (toutes sauf la nôtre, à l'indice 0).
pub fn advance_remote_entities(world: &mut World, step: f64) {
    for (entity, interpolation) in world.entities.iter_mut().zip(world.interpolations.iter_mut()).skip(1) {
        interpolation.advance(step);
        entity.set_position(interpolation.current());
    }
}
