// What the graphics card does with a face, the sky and an entity's box. The colours are the app's
// own bytes as they are: nothing here converts them.

/** Blocks: a corner's eight whole numbers, as `mesh/quads.ts` writes them. */
export const BLOCKS_VERTEX = `
in ivec4 place;
in ivec4 paint;
out vec2 at;
out vec3 spot;
out float far;
flat out int picture;
flat out vec4 tint;
void main() {
  vec3 corner = vec3(place.xyz) / 1024.0;
  at = vec2(paint.xy) / 1024.0;
  picture = place.w;
  tint = vec4(paint.z & 255, (paint.z >> 8) & 255, paint.w & 255, (paint.w >> 8) & 255) / 255.0;
  // Where it is from a section's corner near the bot, for the looks of what's no block: they go on
  // from section to section.
  spot = (modelMatrix * vec4(corner, 1.0)).xyz;
  vec4 seen = modelViewMatrix * vec4(corner, 1.0);
  far = length(seen.xyz);
  gl_Position = projectionMatrix * seen;
}`;

/**
 * `least` is the thinnest that's drawn: 0.5 for what's there or isn't, and next to nothing for
 * what one sees through. What isn't known has lines and what nobody can see has dots, in place in
 * the world and faint with the distance, so that neither looks like a block.
 */
export const BLOCKS_FRAGMENT = `
precision highp sampler2DArray;
uniform sampler2DArray tiles;
uniform float least;
uniform vec3 unknown;
uniform vec3 unknownLine;
uniform vec3 unseen;
uniform vec3 unseenDot;
in vec2 at;
in vec3 spot;
in float far;
flat in int picture;
flat in vec4 tint;
out vec4 color;
void main() {
  // Read before any branch: how far apart two pixels are in the picture is only known here.
  vec4 tile = texture(tiles, vec3(at, float(max(picture, 0))));
  if (picture <= -2) {
    vec3 blur = fwidth(spot);
    float faint = clamp(1.0 - far / 48.0, 0.0, 1.0);
    if (picture == -2) {
      float across = (spot.x + spot.y + spot.z) * 0.5;
      float line = 1.0 - smoothstep(0.06, 0.07 + fwidth(across), abs(fract(across) - 0.5));
      color = vec4(mix(unknown, unknownLine, line * faint), 1.0);
    } else {
      // The two ways along the side; the third is the one it faces.
      vec3 way = abs(normalize(cross(dFdx(spot), dFdy(spot))));
      vec2 on = way.x > 0.5 ? spot.zy : way.y > 0.5 ? spot.xz : spot.xy;
      float from = length(fract(on * 2.0) - 0.5);
      float soft = 2.0 * max(blur.x, max(blur.y, blur.z));
      color = vec4(mix(unseen, unseenDot, (1.0 - smoothstep(0.14, 0.15 + soft, from)) * faint), 1.0);
    }
    return;
  }
  color = picture < 0 ? tint : tile * tint;
  if (color.a < least) discard;
  if (least == 0.5) color.a = 1.0;
}`;

/** The sky, and below the horizon what isn't known: one triangle over the whole picture. */
export const SKY_VERTEX = `
out vec3 way;
void main() {
  vec4 seen = inverse(projectionMatrix) * vec4(position.xy, 1.0, 1.0);
  way = (inverse(viewMatrix) * vec4(seen.xyz, 0.0)).xyz;
  gl_Position = vec4(position.xy, 1.0, 1.0);
}`;
export const SKY_FRAGMENT = `
uniform vec3 sky;
uniform vec3 ground;
in vec3 way;
out vec4 color;
void main() {
  color = vec4(mix(ground, sky, smoothstep(-0.02, 0.02, normalize(way).y)), 1.0);
}`;

/** Entities' boxes, each with a colour of its own. The side they look to is a little lighter. */
export const BOXES_VERTEX = `
in vec3 tone;
flat out vec3 shaded;
void main() {
  vec3 side = mat3(instanceMatrix) * normal;
  float shade = normal.y > 0.5 ? 1.0 : normal.y < -0.5 ? 0.5 : abs(normalize(side).z) * 0.2 + 0.6;
  shaded = normal.z > 0.5 ? mix(tone * shade, vec3(1.0), 0.25) : tone * shade;
  gl_Position = projectionMatrix * modelViewMatrix * instanceMatrix * vec4(position, 1.0);
}`;
export const BOXES_FRAGMENT = `
flat in vec3 shaded;
out vec4 color;
void main() {
  color = vec4(shaded, 1.0);
}`;
