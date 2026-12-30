import { Link } from '@tanstack/react-router'
import { frontOf, inUnit, missing, pointsOf, rowsOf, taken, written } from '../../lib/app-boards'
import { boardsOf, type FolderBoard, folderOf } from '../../lib/folders'
import type { PageValues } from '../../lib/operation-types'
import { fetchPageValues } from '../../server/modules'
import { Level, THREE, TWO } from '../figure'
import { Row, Rows } from '../home/rows'
import { type Live, live } from '../live'
import { serviceTo } from '../shell/open'
import { useModules } from '../tab-status'
import { CAPTION, FOOT } from '../tokens'
import { Board, BoardGrid, Measures } from '../viz'

// The one page of every app that is a folder: the boards its page.json says, filled with what the
// home took of its answers. Which boards there are is known with the first answer of all, so a
// board stands at once and only its values come. Nothing here knows an app.

type Read = () => Live<PageValues | null>
const reads = new Map<string, Read>()

/** An app's values, one read for all that show them. */
function readOf(id: string): Read {
  const known = reads.get(id)
  if (known !== undefined) return known
  const made = live(() => fetchPageValues({ data: { module: id } }), 60_000)
  reads.set(id, made)
  return made
}

export function AppBoards({ id }: { id: string }) {
  const boards = boardsOf(id)
  return boards.length === 0 ? null : <Filled key={id} id={id} boards={boards} />
}

/** What the apps of a place show on its first page, each with the way to its own. */
export function FrontBoards({ place }: { place: string }) {
  return frontOf(useModules(), place).map(({ folder, category, service }) => (
    <Filled
      key={folder.id}
      id={folder.id}
      boards={boardsOf(folder.id).filter((b) => b.front === true)}
      from={
        <Link
          {...(service
            ? serviceTo(folder.id)
            : { to: '/c/$category', params: { category }, search: { tab: folder.id } })}
          className="relative font-medium text-muted-foreground no-underline before:absolute before:-inset-x-2 before:-inset-y-3 hover:text-foreground hover:no-underline"
        >
          {folder.name}
        </Link>
      }
    />
  ))
}

function Filled({
  id,
  boards,
  from,
}: {
  id: string
  boards: readonly FolderBoard[]
  from?: React.ReactNode
}) {
  const { value, failed } = readOf(id)()
  const name = folderOf(id)?.name ?? id
  return (
    <BoardGrid>
      {boards.map((b) => {
        const why =
          value !== null ? missing(b, value, name) : failed ? 'This could not be read now.' : null
        return (
          <Board key={b.title} title={b.title} span={12} aside={from}>
            <Shown board={b} values={value} />
            {why !== null && <p className={CAPTION}>{why}</p>}
            {b.text !== undefined && <p className={FOOT}>{b.text}</p>}
          </Board>
        )
      })}
    </BoardGrid>
  )
}

function Shown({ board, values }: { board: FolderBoard; values: PageValues | null }) {
  const facts = board.facts ?? []
  const lines = board.lines ?? []
  const rows = board.rows === undefined ? null : rowsOf(values, board.rows)
  return (
    <>
      {facts.length > 0 && (
        <Measures
          items={facts.map((f) => {
            const v = taken(values, f.value)
            const warns = f.warnAbove !== undefined && typeof v === 'number' && v > f.warnAbove
            return {
              k: f.name,
              v: written(v, f.unit),
              ...(warns ? { tone: 'warn' as const } : {}),
            }
          })}
        />
      )}
      {lines.length > 0 && (
        <div className={lines.length === 1 ? '' : lines.length === 3 ? THREE : TWO}>
          {lines.map((l) => {
            const points = pointsOf(values, l)
            return (
              <Level
                key={l.name}
                title={l.name}
                values={points.map((p) => p.value)}
                times={points.map((p) => p.time)}
                show={(v) => inUnit(v, l.unit)}
              />
            )
          })}
        </div>
      )}
      {rows !== null &&
        (rows.length === 0 ? (
          <p className={CAPTION}>{values === null ? 'Not read yet.' : 'Nothing here now.'}</p>
        ) : (
          <Rows label={board.title}>
            {rows.map((r, i) => (
              <Row
                // biome-ignore lint/suspicious/noArrayIndexKey: an app's rows have no name of their own.
                key={i}
                face={null}
                name={written(r.title)}
                what={r.text === undefined || r.text === null ? null : written(r.text)}
                value={r.value === undefined || r.value === null ? null : written(r.value)}
              />
            ))}
          </Rows>
        ))}
    </>
  )
}
