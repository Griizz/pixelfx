//! The categories, in gallery order, with a line for each (port of `categories.js`).

pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
}

pub const CATEGORIES: &[Category] = &[
    Category { id: "moves", name: "moves", blurb: "whole attacks, wind-up to recovery, chained from the effects below" },
    Category { id: "fire", name: "fire", blurb: "torches, breath, pillars, walls of flame" },
    Category { id: "explosions", name: "explosions", blurb: "blasts, smoke, fireworks, mushroom clouds" },
    Category { id: "water", name: "water", blurb: "splashes, falls, fountains, waves" },
    Category { id: "ice", name: "ice", blurb: "spikes, novas, freezing, shattering" },
    Category { id: "lightning", name: "lightning", blurb: "strikes, arcs, coils, storms" },
    Category { id: "scifi", name: "sci-fi", blurb: "holograms, shields, scanners, warps" },
    Category { id: "melee", name: "melee", blurb: "slashes, smears, cleaves, combos" },
    Category { id: "impacts", name: "impacts", blurb: "hit sparks, shockwaves, landings" },
    Category { id: "projectiles", name: "projectiles", blurb: "bullets, rockets, lasers, arrows" },
    Category { id: "spawn", name: "spawn & death", blurb: "poofs, portals, souls, shatters" },
    Category { id: "arcane", name: "arcane", blurb: "portals, runes, missiles, beams" },
    Category { id: "holy", name: "holy", blurb: "heals, halos, pillars of light" },
    Category { id: "shadow", name: "shadow", blurb: "curses, voids, tendrils, souls" },
    Category { id: "status", name: "status", blurb: "burning, frozen, poisoned, asleep" },
    Category { id: "nature", name: "nature", blurb: "poison, vines, thorns, quakes" },
    Category { id: "weather", name: "weather", blurb: "rain, snow, fog, aurora" },
    Category { id: "ui", name: "ui", blurb: "level ups, numbers, toasts, countdowns" },
    Category { id: "pickups", name: "pickups", blurb: "coins, gems, chests, potions" },
    Category { id: "transitions", name: "transitions", blurb: "wipes, irises, dissolves" },
    Category { id: "critters", name: "critters", blurb: "slimes, bats, ghosts, frogs" },
];
