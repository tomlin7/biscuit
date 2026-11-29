import React, { useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from '../ui/Icon'
import { useEditor } from '../editor'

export interface ChangedFile {
  path: string
  name: string
  status: 'modified' | 'added' | 'deleted' | 'untracked'
  staged: boolean
}

export interface ScmPanelProps {
  branch?: string
  changedFiles?: ChangedFile[]
  initialCommitMessage?: string
  onCommit?: (message: string) => void
  onOpenFile?: (path: string) => void
}

export function ScmPanel({
  branch = 'main',
  changedFiles: initialChangedFiles,
  initialCommitMessage = '',
  onCommit,
  onOpenFile,
}: ScmPanelProps) {
  const { buffers } = useEditor()
  const [commitMessage, setCommitMessage] = useState(initialCommitMessage)

  // Derive changed files from dirty editor buffers or props
  const [localChanges, setLocalChanges] = useState<ChangedFile[]>(() => {
    if (initialChangedFiles) return initialChangedFiles
    return Object.values(buffers)
      .filter((b) => b.dirty)
      .map((b) => ({
        path: b.path,
        name: b.title || b.path.split('/').pop() || b.path,
        status: 'modified',
        staged: false,
      }))
  })

  // Synchronize dirty buffers
  const changes = localChanges
  const staged = changes.filter((f) => f.staged)
  const unstaged = changes.filter((f) => !f.staged)

  const toggleStage = (path: string) => {
    setLocalChanges((prev) =>
      prev.map((f) => (f.path === path ? { ...f, staged: !f.staged } : f))
    )
  }

  const stageAll = () => {
    setLocalChanges((prev) => prev.map((f) => ({ ...f, staged: true })))
  }

  const unstageAll = () => {
    setLocalChanges((prev) => prev.map((f) => ({ ...f, staged: false })))
  }

  const handleCommit = () => {
    if (!commitMessage.trim()) return
    onCommit?.(commitMessage)
    setCommitMessage('')
    // Clear staged files
    setLocalChanges((prev) => prev.filter((f) => !f.staged))
  }

  return (
    <div
      testId="scm-sidebar-panel"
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
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
          <text style={{ fontSize: 11, fontWeight: 'bold', color: '#a1a1aa' }}>
            SOURCE CONTROL
          </text>
          <div
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 4,
              backgroundColor: '#27272a',
              borderRadius: 4,
              paddingLeft: 6,
              paddingRight: 6,
              height: 18,
            }}
          >
            <Icon name="gitBranch" size={11} color="#e2795b" />
            <text style={{ fontSize: 10, color: '#f4f4f5' }}>{branch}</text>
          </div>
        </div>

        <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
          <Button
            testId="scm-refresh-btn"
            style={{
              padding: 4,
              backgroundColor: 'transparent',
              borderRadius: 4,
              cursor: 'pointer',
            }}
          >
            <Icon name="rotateCcw" size={12} color="#a1a1aa" />
          </Button>
        </div>
      </div>

      {/* Commit Composer Box */}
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
        <input
          testId="scm-commit-input"
          value={commitMessage}
          onChange={(e: any) => setCommitMessage(e.target.value)}
          placeholder="Message (Ctrl+Enter to commit)"
          style={{
            backgroundColor: '#141416',
            borderRadius: 4,
            borderWidth: 1,
            borderColor: '#27272a',
            paddingLeft: 8,
            paddingRight: 8,
            height: 28,
            color: '#f4f4f5',
            fontSize: 12,
          }}
        />

        <Button
          testId="scm-commit-btn"
          onClick={handleCommit}
          disabled={!commitMessage.trim()}
          style={{
            display: 'flex',
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'center',
            gap: 6,
            height: 28,
            backgroundColor: commitMessage.trim() ? '#e2795b' : '#27272a',
            borderRadius: 4,
            cursor: commitMessage.trim() ? 'pointer' : 'default',
            hover: { backgroundColor: commitMessage.trim() ? '#ea580c' : '#27272a' },
          }}
        >
          <Icon name="check" size={12} color={commitMessage.trim() ? '#ffffff' : '#71717a'} />
          <text
            style={{
              fontSize: 12,
              fontWeight: '500',
              color: commitMessage.trim() ? '#ffffff' : '#71717a',
            }}
          >
            Commit
          </text>
        </Button>
      </div>

      {/* File Sections */}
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
        {/* Staged Changes */}
        {staged.length > 0 && (
          <div style={{ display: 'flex', flexDirection: 'column', marginBottom: 8 }}>
            <div
              style={{
                display: 'flex',
                flexDirection: 'row',
                alignItems: 'center',
                justifyContent: 'space-between',
                paddingLeft: 12,
                paddingRight: 8,
                height: 24,
              }}
            >
              <text style={{ fontSize: 11, fontWeight: 'bold', color: '#a1a1aa' }}>
                {`STAGED CHANGES (${staged.length})`}
              </text>
              <Button
                testId="scm-unstage-all-btn"
                onClick={unstageAll}
                style={{ padding: 2, cursor: 'pointer' }}
              >
                <text style={{ fontSize: 10, color: '#e2795b' }}>Unstage All</text>
              </Button>
            </div>

            {staged.map((f) => (
              <div
                key={f.path}
                testId={`scm-staged-file-${f.name}`}
                style={{
                  display: 'flex',
                  flexDirection: 'row',
                  alignItems: 'center',
                  paddingLeft: 16,
                  paddingRight: 8,
                  height: 24,
                  gap: 6,
                  cursor: 'pointer',
                  hover: { backgroundColor: '#202024' },
                }}
              >
                <text
                  onClick={() => onOpenFile?.(f.path)}
                  style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}
                >
                  {f.name}
                </text>
                <text style={{ fontSize: 10, color: '#10b981' }}>M</text>
                <Button
                  testId={`scm-unstage-btn-${f.name}`}
                  onClick={() => toggleStage(f.path)}
                  style={{ padding: 2, cursor: 'pointer' }}
                >
                  <Icon name="close" size={11} color="#71717a" />
                </Button>
              </div>
            ))}
          </div>
        )}

        {/* Changes / Unstaged */}
        <div style={{ display: 'flex', flexDirection: 'column' }}>
          <div
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              justifyContent: 'space-between',
              paddingLeft: 12,
              paddingRight: 8,
              height: 24,
            }}
          >
            <text style={{ fontSize: 11, fontWeight: 'bold', color: '#a1a1aa' }}>
              {`CHANGES (${unstaged.length})`}
            </text>
            {unstaged.length > 0 && (
              <Button
                testId="scm-stage-all-btn"
                onClick={stageAll}
                style={{ padding: 2, cursor: 'pointer' }}
              >
                <text style={{ fontSize: 10, color: '#e2795b' }}>Stage All</text>
              </Button>
            )}
          </div>

          {unstaged.length === 0 ? (
            <div style={{ padding: 16, alignItems: 'center', justifyContent: 'center' }}>
              <text style={{ fontSize: 11, color: '#71717a' }}>No changes in working tree.</text>
            </div>
          ) : (
            unstaged.map((f) => (
              <div
                key={f.path}
                testId={`scm-unstaged-file-${f.name}`}
                style={{
                  display: 'flex',
                  flexDirection: 'row',
                  alignItems: 'center',
                  paddingLeft: 16,
                  paddingRight: 8,
                  height: 24,
                  gap: 6,
                  cursor: 'pointer',
                  hover: { backgroundColor: '#202024' },
                }}
              >
                <text
                  onClick={() => onOpenFile?.(f.path)}
                  style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}
                >
                  {f.name}
                </text>
                <text style={{ fontSize: 10, color: '#eab308' }}>M</text>
                <Button
                  testId={`scm-stage-btn-${f.name}`}
                  onClick={() => toggleStage(f.path)}
                  style={{ padding: 2, cursor: 'pointer' }}
                >
                  <Icon name="plus" size={11} color="#71717a" />
                </Button>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  )
}
