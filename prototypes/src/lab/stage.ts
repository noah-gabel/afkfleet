// What the motion lab hands each of its small stages.
export interface StageProps {
  /** Its element's name: `lab-sheet-1`. */
  name: string;
  /** Whether the moment has happened: a change of it plays the motion, there or back. */
  there: boolean;
  /** How many times slower everything goes, also what isn't a motion of the app: a progress. */
  slow: number;
  /** Its own control was pressed: the same as the cell's button. */
  onPress: () => void;
  /** It went there or back by itself. */
  onThere: (there: boolean) => void;
}
