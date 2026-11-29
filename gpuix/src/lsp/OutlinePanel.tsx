import React, { useMemo } from 'react'
import { Icon } from '../ui/Icon'
import { useEditor } from '../editor'

export interface OutlineSymbol {
  name: string
  kind: 'class' | 'interface' | 'function' | 'variable' | 'export'
  line: number
}

export interface OutlinePanelProps {
  onSelectSymbol?: (symbol: OutlineSymbol) => void
}

export function OutlinePanel({ onSelectSymbol }: OutlinePanelProps) {
  const { buffers, activeBufferId } = useEditor()
  const activeBuffer = activeBufferId ? buffers[activeBufferId] : undefined

  // Parse basic symbols from content (functions, classes, exports)
  const symbols = useMemo(() => {
    if (!activeBuffer) return []
    const lines = activeBuffer.content.split('\n')
    const list: OutlineSymbol[] = []

    for (let i = 0; i < lines.length; i++) {
      const line = lines[i].trim()
      const lineNum = i + 1

      if (line.match(/^export\s+(default\s+)?(function|class|const|let|var|interface|type)\s+/)) {
        const match = line.match(
          /^export\s+(default\s+)?(function|class|const|let|var|interface|type)\s+([A-Za-z0-9_$]+)/
        )
        if (match && match[3]) {
          const kind = match[2] === 'class' ? 'class' : match[2] === 'interface' ? 'interface' : match[2] === 'function' ? 'function' : 'export'
          list.push({ name: match[3], kind, line: lineNum })
        }
      } else if (line.match(/^(function|class|interface)\s+([A-Za-z0-9_$]+)/)) {
        const match = line.match(/^(function|class|interface)\s+([A-Za-z0-9_$]+)/)
        if (match && match[2]) {
          const kind = match[1] === 'class' ? 'class' : match[1] === 'interface' ? 'interface' : 'function'
          list.push({ name: match[2], kind, line: lineNum })
        }
      } else if (line.match(/^(const|let|var)\s+([A-Za-z0-9_$]+)\s*=/)) {
        const match = line.match(/^(const|let|var)\s+([A-Za-z0-9_$]+)\s*=/)
        if (match && match[2]) {
          list.push({ name: match[2], kind: 'variable', line: lineNum })
        }
      }
    }
    return list
  }, [activeBuffer])

  return (
    <div
      testId="outline-sidebar-panel"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        height: '100%',
        backgroundColor: '#18181b',
        color: '#f4f4f5',
        overflow: 'hidden',
        userSelect: 'none',
      }}
    >
      {/* Panel Header */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          justifyContent: 'space-between',
          paddingLeft: 12,
          paddingRight: 12,
          height: 32,
          borderBottomWidth: 1,
          borderColor: '#27272a',
        }}
      >
        <text style={{ fontSize: 11, fontWeight: 'bold', color: '#a1a1aa' }}>
          OUTLINE
        </text>
      </div>

      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          flexGrow: 1,
          overflowY: 'auto',
          paddingTop: 4,
          paddingBottom: 4,
        }}
      >
        {!activeBuffer ? (
          <div style={{ padding: 16, alignItems: 'center', justifyContent: 'center' }}>
            <text style={{ fontSize: 11, color: '#71717a' }}>No active editor open.</text>
          </div>
        ) : symbols.length === 0 ? (
          <div style={{ padding: 16, alignItems: 'center', justifyContent: 'center' }}>
            <text style={{ fontSize: 11, color: '#71717a' }}>No symbols found in {activeBuffer.title}.</text>
          </div>
        ) : (
          symbols.map((sym, idx) => {
            const badgeColor =
              sym.kind === 'class'
                ? '#f59e0b'
                : sym.kind === 'interface'
                ? '#3b82f6'
                : sym.kind === 'function'
                ? '#8b5cf6'
                : '#10b981'

            return (
              <div
                key={`${sym.name}:${sym.line}:${idx}`}
                testId={`outline-symbol-${sym.name}`}
                onClick={() => onSelectSymbol?.(sym)}
                style={{
                  display: 'flex',
                  flexDirection: 'row',
                  alignItems: 'center',
                  paddingLeft: 16,
                  paddingRight: 12,
                  height: 24,
                  gap: 8,
                  cursor: 'pointer',
                  hover: { backgroundColor: '#202024' },
                }}
              >
                <div
                  style={{
                    width: 14,
                    height: 14,
                    borderRadius: 2,
                    backgroundColor: `${badgeColor}33`,
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                  }}
                >
                  <text style={{ fontSize: 9, fontWeight: 'bold', color: badgeColor }}>
                    {sym.kind.charAt(0).toUpperCase()}
                  </text>
                </div>
                <text style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}>
                  {sym.name}
                </text>
                <text style={{ fontSize: 10, color: '#71717a' }}>
                  :{sym.line}
                </text>
              </div>
            )
          })
        )}
      </div>
    </div>
  )
}
