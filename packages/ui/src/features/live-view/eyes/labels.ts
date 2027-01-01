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
  Vector3,
} from "three";

import type { SceneEntity } from "../core/protocol";
import { type Box, firstOf, isCalled, MOST_NAMES, roomFor } from "../names";
import type { Palette } from "../palette";
import { calledOf, shortened } from "../texts";

/** A letter's height, and the room around a name, in CSS pixels. */
const LETTERS = 12;
const ROOM = 4;
/** How far two names over each other are apart, in CSS pixels. */
const APART = 2;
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

/** How large the picture is, in CSS pixels. */
interface Size {
  readonly width: number;
  readonly height: number;
}

export class Labels {
  readonly group = new Group();
  private readonly at = new Vector3();
  private readonly eye = new Vector3();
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

  /**
   * Puts a name over whoever is in the picture and has one: twelve at most, players first. Each is
   * as large on the screen however far it is, and one that would lie on another stands over it.
   */
  place(entities: readonly SceneEntity[], camera: PerspectiveCamera, size: Size): void {
    camera.updateMatrixWorld();
    const seen = new Map<number, { readonly x: number; readonly y: number }>();
    for (const one of entities) {
      const at = this.at.set(one.x, one.y + one.height + OVER, one.z);
      // Behind the eyes everything is upside down: that's nowhere on the screen.
      const ahead =
        isCalled(one) && this.eye.copy(at).applyMatrix4(camera.matrixWorldInverse).z < 0;
      if (ahead && Math.abs(at.project(camera).x) <= 1 && Math.abs(at.y) <= 1) {
        seen.set(one.id, { x: ((at.x + 1) / 2) * size.width, y: ((1 - at.y) / 2) * size.height });
      }
    }
    const named = firstOf(
      entities.filter(({ id }) => seen.has(id)),
      camera.position,
    ).slice(0, MOST_NAMES);
    const there = new Set(named.map(({ id }) => id));
    for (const [id, { label }] of this.byId) {
      if (!there.has(id)) {
        this.drop(id, label);
      }
    }
    const pixel = (2 * Math.tan((camera.fov * Math.PI) / 360)) / Math.max(1, size.height);
    const taken: Box[] = [];
    for (const entity of named) {
      const label = this.labelOf(entity);
      const at = seen.get(entity.id);
      if (label === undefined || at === undefined) {
        continue;
      }
      const { sprite, width, height } = label;
      const line = height + APART;
      const box = roomFor(
        Array.from({ length: MOST_NAMES + 1 }, (_, n) => ({
          x: at.x - width / 2,
          y: at.y - height - n * line,
          width,
          height,
        })),
        taken,
      );
      sprite.visible = box !== undefined;
      if (box !== undefined) {
        taken.push(box);
        sprite.position.set(entity.x, entity.y + entity.height + OVER, entity.z);
        sprite.scale.set(width * pixel, height * pixel, 1);
        // Its foot is over the head, or as many lines higher as there are names under it.
        sprite.center.set(0.5, (box.y + height - at.y) / height);
      }
    }
  }

  /** The name over an entity, painted anew if it's another one. */
  private labelOf(entity: SceneEntity): Label | undefined {
    const text = shortened(calledOf(entity));
    const has = this.byId.get(entity.id);
    if (has?.text === text) {
      return has.label;
    }
    if (has !== undefined) {
      this.drop(entity.id, has.label);
    }
    const label = this.made(text);
    if (label !== undefined) {
      this.byId.set(entity.id, { label, text });
      this.group.add(label.sprite);
    }
    return label;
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
