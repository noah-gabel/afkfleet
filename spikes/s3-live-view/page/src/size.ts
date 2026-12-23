// What the live view takes of three.js and nothing else: the bundle's size after tree-shaking.
import { View } from "./view";
import { frames, World } from "./world";

Object.assign(globalThis, { View, World, frames });
