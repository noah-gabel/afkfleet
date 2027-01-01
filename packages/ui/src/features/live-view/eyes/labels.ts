// Names over entities' heads. A name may be a server's text: it's painted as letters on a canvas,
// which reads no HTML, and what's too long is cut.
import {
  CanvasTexture,
  Group,
  LinearFilter,
  type PerspectiveCamera,
  Sprite,
  SpriteMaterial,
  SRGBColorSpace,
} from "three";

import type { SceneEntity } from "../core/protocol";
import type { Palette } from "../palette";
import { shapeOf } from "../shapes";
import { calledOf, shortened } from "../texts";

/** The most names at once, the nearest of them: each is a texture of its own. */
export const MAX_LABELS = 64;
/** A letter's height, and the room around a name, in CSS pixels. */
const LETTERS = 12;
const ROOM = 4;
/** How far over its head a name stands, in blocks. */
const OVER = 0.3;

interface Label {
  readonly sprite: Sprite;
  /** In CSS pixels. */
  readonly width: number;
  readonly height: number;
}

/** How a name is painted: the app's letters and colours, and how fine the screen is. */
export interface Ink {
  readonly palette: Palette;
  readonly font: string;
  readonly ratio: number;
}

export class Labels {
  readonly group = new Group();
  private readonly byId = new Map<number, { label: Label; text: string }>();
  private ink: Ink | undefined;

  /** Other letters or colours: every name is painted anew. */
  paint(ink: Ink): void {
    this.ink = ink;
    this.clear();
  }

  /** How many names there are. */
  get count(): number {
    return this.byId.size;
  }

  /** Puts a name over each of the nearest to the eye that has one. */
  place(entities: readonly SceneEntity[], eye: { x: number; y: number; z: number }): void {
    const far = (one: SceneEntity) => Math.hypot(one.x - eye.x, one.y - eye.y, one.z - eye.z);
    const named = entities
      .filter((one) => one.name !== "" || shapeOf(one.kind).labelled)
      .sort((one, next) => far(one) - far(next))
      .slice(0, MAX_LABELS);
    const there = new Set(named.map(({ id }) => id));
    for (const [id, { label }] of this.byId) {
      if (!there.has(id)) {
        this.drop(id, label);
      }
    }
    for (const entity of named) {
      const text = shortened(calledOf(entity));
      let has = this.byId.get(entity.id);
      if (has !== undefined && has.text !== text) {
        this.drop(entity.id, has.label);
        has = undefined;
      }
      if (has === undefined) {
        const label = this.made(text);
        if (label === undefined) {
          continue;
        }
        has = { label, text };
        this.byId.set(entity.id, has);
        this.group.add(label.sprite);
      }
      has.label.sprite.position.set(entity.x, entity.y + entity.height + OVER, entity.z);
    }
  }

  /** Keeps every name as large on the screen, however far it is. */
  scale(camera: PerspectiveCamera, height: number): void {
    const pixel = (2 * Math.tan((camera.fov * Math.PI) / 360)) / Math.max(1, height);
    for (const { label } of this.byId.values()) {
      label.sprite.scale.set(label.width * pixel, label.height * pixel, 1);
    }
  }

  clear(): void {
    for (const [id, { label }] of this.byId) {
      this.drop(id, label);
    }
  }

  private drop(id: number, { sprite }: Label): void {
    this.byId.delete(id);
    this.group.remove(sprite);
    sprite.material.map?.dispose();
    sprite.material.dispose();
  }

  private made(text: string): Label | undefined {
    const { ink } = this;
    const canvas = document.createElement("canvas");
    const context = canvas.getContext("2d");
    if (ink === undefined || context === null) {
      return undefined;
    }
    const font = `600 ${LETTERS}px ${ink.font}`;
    context.font = font;
    const width = Math.ceil(context.measureText(text).width) + 2 * ROOM;
    const height = LETTERS + 2 * ROOM;
    canvas.width = Math.ceil(width * ink.ratio);
    canvas.height = Math.ceil(height * ink.ratio);
    context.scale(ink.ratio, ink.ratio);
    // A canvas that got another size has forgotten its letters.
    context.font = font;
    context.textBaseline = "middle";
    context.fillStyle = ink.palette.label;
    context.fillRect(0, 0, width, height);
    context.fillStyle = ink.palette.labelText;
    context.fillText(text, ROOM, height / 2);
    const map = new CanvasTexture(canvas);
    map.colorSpace = SRGBColorSpace;
    map.minFilter = LinearFilter;
    map.generateMipmaps = false;
    const sprite = new Sprite(new SpriteMaterial({ map, sizeAttenuation: false }));
    sprite.center.set(0.5, 0);
    return { sprite, width, height };
  }
}
