import React, { useState, useMemo } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from '../ui/Icon'
import { useEditor } from '../editor'

export interface SearchHit {
  path: string
  fileName: string
  line: number
  column: number
  preview: string
}

export interface SearchPanelProps {
  initialQuery?: string
  onOpenHit?: (hit: SearchHit) => void
}

export function SearchPanel({ initialQuery = '', onOpenHit }: SearchPanelProps) {
  const [query, setQuery] = useState(initialQuery)
  const [replaceText, setReplaceText] = useState('')
  const [showReplace, setShowReplace] = useState(false)
  const [matchCase, setMatchCase] = useState(false)
  const [wholeWord, setWholeWord] = useState(false)
  const [useRegex, setUseRegex] = useState(false)
  const [expandedFiles, setExpandedFiles] = useState<Record<string, boolean>>({})

  const { buffers } = useEditor()

  // Compute search hits across active buffers or workspace entries
  const hitsByFile = useMemo(() => {
    if (!query.trim()) return []

    const results: { file: string; hits: SearchHit[] }[] = []

    try {
      let regex: RegExp
      let pattern = query
      if (!useRegex) {
        pattern = pattern.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
      }
      if (wholeWord) {
        pattern = `\\b${pattern}\\b`
      }
      regex = new RegExp(pattern, matchCase ? 'g' : 'gi')

      // Search inside loaded editor buffers
      for (const [id, buf] of Object.entries(buffers)) {
        const lines = buf.content.split('\n')
        const fileHits: SearchHit[] = []

        for (let i = 0; i < lines.length; i++) {
          const lineStr = lines[i]
          regex.lastIndex = 0
          let match: RegExpExecArray | null
          while ((match = regex.exec(lineStr)) !== null) {
            fileHits.push({
              path: buf.path,
              fileName: buf.title || buf.path.split('/').pop() || buf.path,
              line: i + 1,
              column: match.index + 1,
              preview: lineStr.trim(),
            })
            if (!regex.global) break
          }
        }

        if (fileHits.length > 0) {
          results.push({ file: buf.path, hits: fileHits })
        }
      }
    } catch {
      // Invalid regex pattern while typing
    }

    return results
  }, [query, buffers, matchCase, wholeWord, useRegex])

  const totalHits = useMemo(() => {
    return hitsByFile.reduce((acc, curr) => acc + curr.hits.length, 0)
  }, [hitsByFile])

  const toggleFile = (path: string) => {
    setExpandedFiles((prev) => ({
      ...prev,
      [path]: prev[path] === undefined ? false : !prev[path],
    }))
  }

  return (
    <div
      testId="search-sidebar-panel"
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
          SEARCH
        </text>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
          <Button
            testId="search-toggle-replace-btn"
            onClick={() => setShowReplace((v) => !v)}
            style={{
              padding: 4,
              backgroundColor: showReplace ? '#27272a' : 'transparent',
              borderRadius: 4,
              cursor: 'pointer',
            }}
          >
            <Icon name="chevronRight" size={12} color={showReplace ? '#e2795b' : '#71717a'} />
          </Button>
        </div>
      </div>

      {/* Inputs Section */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          padding: 10,
          gap: 6,
          borderBottomWidth: 1,
          borderColor: '#27272a',
        }}
      >
        {/* Search Input Box */}
        <div
          style={{
            display: 'flex',
            flexDirection: 'row',
            alignItems: 'center',
            backgroundColor: '#141416',
            borderRadius: 4,
            borderWidth: 1,
            borderColor: '#27272a',
            paddingLeft: 6,
            paddingRight: 6,
            height: 26,
            gap: 4,
          }}
        >
          <Icon name="search" size={13} color="#71717a" />
          <input
            testId="search-query-input"
            value={query}
            onChange={(e: any) => setQuery(e.target.value)}
            placeholder="Search"
            style={{
              flexGrow: 1,
              backgroundColor: 'transparent',
              borderWidth: 0,
              color: '#f4f4f5',
              fontSize: 12,
            }}
          />

          {/* Search Modifiers */}
          <div style={{ display: 'flex', flexDirection: 'row', gap: 2 }}>
            <Button
              testId="search-match-case-btn"
              onClick={() => setMatchCase((v) => !v)}
              style={{
                paddingLeft: 4,
                paddingRight: 4,
                height: 18,
                borderRadius: 2,
                backgroundColor: matchCase ? '#e2795b33' : 'transparent',
                cursor: 'pointer',
              }}
            >
              <text style={{ fontSize: 10, fontWeight: 'bold', color: matchCase ? '#e2795b' : '#71717a' }}>
                Aa
              </text>
            </Button>
            <Button
              testId="search-whole-word-btn"
              onClick={() => setWholeWord((v) => !v)}
              style={{
                paddingLeft: 4,
                paddingRight: 4,
                height: 18,
                borderRadius: 2,
                backgroundColor: wholeWord ? '#e2795b33' : 'transparent',
                cursor: 'pointer',
              }}
            >
              <text style={{ fontSize: 10, fontWeight: 'bold', color: wholeWord ? '#e2795b' : '#71717a' }}>
                \b
              </text>
            </Button>
            <Button
              testId="search-regex-btn"
              onClick={() => setUseRegex((v) => !v)}
              style={{
                paddingLeft: 4,
                paddingRight: 4,
                height: 18,
                borderRadius: 2,
                backgroundColor: useRegex ? '#e2795b33' : 'transparent',
                cursor: 'pointer',
              }}
            >
              <text style={{ fontSize: 10, fontWeight: 'bold', color: useRegex ? '#e2795b' : '#71717a' }}>
                .*
              </text>
            </Button>
          </div>
        </div>

        {/* Replace Input Box */}
        {showReplace && (
          <div
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              backgroundColor: '#141416',
              borderRadius: 4,
              borderWidth: 1,
              borderColor: '#27272a',
              paddingLeft: 6,
              paddingRight: 6,
              height: 26,
              gap: 4,
            }}
          >
            <Icon name="rotateCcw" size={13} color="#71717a" />
            <input
              testId="search-replace-input"
              value={replaceText}
              onChange={(e: any) => setReplaceText(e.target.value)}
              placeholder="Replace"
              style={{
                flexGrow: 1,
                backgroundColor: 'transparent',
                borderWidth: 0,
                color: '#f4f4f5',
                fontSize: 12,
              }}
            />
          </div>
        )}

        {/* Hits summary */}
        {query.trim().length > 0 && (
          <text style={{ fontSize: 11, color: '#71717a' }}>
            {totalHits === 0
              ? 'No results found.'
              : `${totalHits} result${totalHits === 1 ? '' : 's'} across ${hitsByFile.length} file${hitsByFile.length === 1 ? '' : 's'}`}
          </text>
        )}
      </div>

      {/* Results Tree */}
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
        {hitsByFile.map((item) => {
          const isCollapsed = expandedFiles[item.file] === false
          const fileName = item.hits[0]?.fileName || item.file

          return (
            <div key={item.file} style={{ display: 'flex', flexDirection: 'column' }}>
              {/* File header row */}
              <div
                testId={`search-file-group-${fileName}`}
                onClick={() => toggleFile(item.file)}
                style={{
                  display: 'flex',
                  flexDirection: 'row',
                  alignItems: 'center',
                  paddingLeft: 8,
                  paddingRight: 8,
                  height: 24,
                  gap: 6,
                  cursor: 'pointer',
                  hover: { backgroundColor: '#27272a' },
                }}
              >
                <Icon
                  name={isCollapsed ? 'chevronRight' : 'chevronDown'}
                  size={12}
                  color="#a1a1aa"
                />
                <Icon name="folder" size={13} color="#e2795b" />
                <text style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}>
                  {fileName}
                </text>
                <div
                  style={{
                    backgroundColor: '#27272a',
                    borderRadius: 8,
                    paddingLeft: 6,
                    paddingRight: 6,
                    height: 16,
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                  }}
                >
                  <text style={{ fontSize: 10, color: '#a1a1aa' }}>
                    {item.hits.length}
                  </text>
                </div>
              </div>

              {/* Match line rows */}
              {!isCollapsed &&
                item.hits.map((hit, idx) => (
                  <div
                    key={`${hit.line}:${hit.column}:${idx}`}
                    testId={`search-hit-line-${hit.line}`}
                    onClick={() => onOpenHit?.(hit)}
                    style={{
                      display: 'flex',
                      flexDirection: 'row',
                      alignItems: 'center',
                      paddingLeft: 28,
                      paddingRight: 8,
                      height: 22,
                      gap: 8,
                      cursor: 'pointer',
                      hover: { backgroundColor: '#202024' },
                    }}
                  >
                    <text style={{ fontSize: 10, color: '#71717a', width: 28 }}>
                      {hit.line}
                    </text>
                    <text
                      style={{
                        fontSize: 11,
                        color: '#d4d4d8',
                        overflow: 'hidden',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      {hit.preview}
                    </text>
                  </div>
                ))}
            </div>
          )
        })}
      </div>
    </div>
  )
}
