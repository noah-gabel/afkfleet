// The busy farm the feed is measured in, as commands for the console of a flat 26.4.1 server
// (`just mc-up`), one a line: node scripts/places.mjs > commands.txt
//
// It fills the 5×5 chunks around (2056, 2056): crops and water, piston machines on observer
// clocks, redstone, dispensers with water, droppers feeding water streams into hoppers, and
// animals. Normal terrain needs no commands: compose.normal.yaml.
const lines = [];
const say = (line) => lines.push(line);
let seed = 26041;
const random = () => {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return seed / 2 ** 32;
};
const pick = (list) => list[Math.floor(random() * list.length)];
const whole = (low, high) => low + Math.floor(random() * (high - low + 1));

function farm() {
  const low = 2056 - 40;
  say(`forceload add ${low} ${low} ${low + 79} ${low + 79}`);
  // The flat world's grass is at y -61, so the machines stand on -60.
  const y = -60;
  // Four fields of 18×18 with water every ninth row: crops of every age, still growing.
  for (const [n, crop] of ["wheat", "carrots", "potatoes", "beetroots"].entries()) {
    const [x, z] = [low + 2 + (n % 2) * 20, low + 2 + (n >> 1) * 20];
    say(`fill ${x} ${y - 1} ${z} ${x + 17} ${y - 1} ${z + 17} farmland[moisture=7]`);
    for (const row of [4, 13])
      say(`fill ${x} ${y - 1} ${z + row} ${x + 17} ${y - 1} ${z + row} water`);
    for (let dz = 0; dz < 18; dz += 1) {
      for (let dx = 0; dx < 18; dx += 1) {
        if (dz !== 4 && dz !== 13) {
          say(
            `setblock ${x + dx} ${y} ${z + dz} ${crop}[age=${whole(0, crop === "beetroots" ? 3 : 7)}]`,
          );
        }
      }
    }
  }
  // 36 piston machines: two observers watching each other are a clock without an end; the
  // sticky piston on the upper one moves two blocks up and down.
  for (let n = 0; n < 36; n += 1) {
    const [x, z] = [low + 44 + (n % 6) * 5, low + 2 + Math.floor(n / 6) * 5];
    say(`setblock ${x} ${y + 2} ${z} sticky_piston[facing=up]`);
    say(`setblock ${x} ${y + 3} ${z} hay_block`);
    say(`setblock ${x} ${y + 4} ${z} oak_planks`);
    // Redstone beside the lower one's back flickers with it, and so does a lamp.
    say(`setblock ${x + 1} ${y - 1} ${z} redstone_lamp`);
    say(`setblock ${x} ${y} ${z} observer[facing=up]`);
    say(`setblock ${x} ${y + 1} ${z} observer[facing=down]`);
  }
  // Six lines of fourteen redstone dust, each on a clock of its own.
  for (let line = 0; line < 6; line += 1) {
    const [x, z] = [low + 44, low + 34 + line * 3];
    say(`fill ${x + 2} ${y} ${z} ${x + 15} ${y} ${z} redstone_wire`);
    say(`setblock ${x + 16} ${y} ${z} redstone_lamp`);
    say(`setblock ${x + 1} ${y} ${z} observer[facing=west]`);
    say(`setblock ${x} ${y} ${z} observer[facing=east]`);
  }
  // Four sorting lines: a dropper on a clock throws items into a stream, hoppers take them up.
  for (let line = 0; line < 4; line += 1) {
    const [x, z] = [low + 4, low + 46 + line * 5];
    say(`fill ${x} ${y} ${z - 1} ${x + 24} ${y + 1} ${z + 1} glass`);
    say(`fill ${x + 1} ${y} ${z} ${x + 23} ${y + 1} ${z} air`);
    say(`fill ${x + 9} ${y - 1} ${z} ${x + 23} ${y - 1} ${z} hopper[facing=down]`);
    say(`fill ${x + 9} ${y - 2} ${z} ${x + 23} ${y - 2} ${z} chest`);
    say(`setblock ${x + 1} ${y} ${z} water`);
    say(`setblock ${x + 1} ${y + 2} ${z} dropper[facing=down]`);
    for (let slot = 0; slot < 9; slot += 1) {
      say(
        `item replace block ${x + 1} ${y + 2} ${z} container.${slot} with ${pick(["wheat", "carrot", "bone", "string", "iron_ingot", "gunpowder"])} 64`,
      );
    }
    say(`setblock ${x + 1} ${y + 3} ${z} observer[facing=up]`);
    say(`setblock ${x + 1} ${y + 4} ${z} observer[facing=down]`);
  }
  // Three dispensers on slow clocks (a repeater's loop) put water down and take it up again.
  for (let n = 0; n < 3; n += 1) {
    const [x, z] = [low + 46 + n * 11, low + 62];
    say(`setblock ${x} ${y + 1} ${z} dispenser[facing=south]`);
    say(`setblock ${x} ${y} ${z} stone`);
    say(`item replace block ${x} ${y + 1} ${z} container.0 with water_bucket`);
    say(`setblock ${x} ${y + 2} ${z} observer[facing=up]`);
    say(`setblock ${x} ${y + 3} ${z} observer[facing=down]`);
  }
  // Pens with 80 animals, a fence around.
  say(`fill ${low + 2} ${y} ${low + 66} ${low + 40} ${y} ${low + 78} oak_fence`);
  say(`fill ${low + 3} ${y} ${low + 67} ${low + 39} ${y} ${low + 77} air`);
  for (let n = 0; n < 80; n += 1) {
    say(
      `summon ${pick(["cow", "sheep", "chicken", "pig"])} ${whole(low + 4, low + 38)} ${y} ${whole(low + 68, low + 76)}`,
    );
  }
  say(`setblock 2056 ${y} 2056 air`);
  say(`say farm: stand at 2056 ${y} 2056`);
}

farm();
console.log(lines.join("\n"));
