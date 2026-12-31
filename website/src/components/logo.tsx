import { dots, NAME as PICTURE } from "../../../look/dots.ts";
import { NAME } from "~/names";

const { path, w, h } = dots(PICTURE);

/** The name in dots of 2 CSS px. */
export function Logo() {
  return (
    <svg width={w * 2} height={h * 2} viewBox={`0 0 ${w} ${h}`} shapeRendering="crispEdges" fill="currentColor" role="img" aria-label={NAME}>
      <path d={path} />
    </svg>
  );
}
