import type { Desk, InitInput } from './engine.js';

export type Side = 'center' | 'left' | 'right' | 'bottom';
export type Axis = 'horizontal' | 'vertical';
export type Bounds = readonly [x: number, y: number, width: number, height: number];
export type Edge = 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w' | 'nw';
export type DockNode =
  | { readonly kind: 'tabs'; readonly tabs: readonly string[]; readonly selected: string | null }
  | { readonly kind: 'split'; readonly axis: Axis; readonly children: readonly DockNode[];
      readonly sizes: readonly (number | null)[] };
export interface Region {
  readonly side: Side;
  readonly root: DockNode;
  readonly size: number;
  readonly open: boolean;
  readonly collapsible: boolean;
}
export interface Panel {
  readonly id: string;
  readonly minimized: boolean;
  readonly maximized: boolean;
  readonly topmost: boolean;
  readonly side: Side | null;
  readonly rect: Bounds | null;
  readonly lastRect: Bounds | null;
}
export interface Snapshot {
  readonly active: string | null;
  readonly focus: string | null;
  readonly maximized: string | null;
  readonly windows: readonly string[];
  readonly panels: readonly Panel[];
  readonly selected: Readonly<Record<Side, string | null>>;
  readonly regions: readonly Region[];
  readonly canUndo: boolean;
  readonly canRedo: boolean;
}
export interface Policy {
  close?: 'allow' | 'deny' | 'confirm';
  deny?: readonly ('move' | 'dock' | 'float' | 'resize' | 'pin' | 'minimize' | 'maximize')[];
}
export interface Report { readonly ignored: readonly string[]; readonly added: readonly string[] }
export interface SnapPreview { readonly target: Exclude<Side, 'center'> | 'maximize'; readonly rect: Bounds }

/** Borrowed only inside a synchronous update. The adapter owns the WASM handle. */
export type Commands = Omit<Desk, 'free' | 'dock' | 'split' | 'arrange' | 'resize_edge' | 'set_policy' | symbol> & {
  dock(id: string, side: Side): void;
  split(id: string, target: string, axis: Axis): boolean;
  arrange(mode: 'cascade' | 'tile' | 'columns' | 'rows', width: number, height: number): boolean;
  resize_edge(id: string, edge: Edge, x: number, y: number, width: number, height: number,
              dx: number, dy: number, minWidth: number, minHeight: number, vw: number, vh: number): boolean;
};
export interface Workspace {
  read(): Snapshot;
  update<T>(operation: (desk: Commands) => T): T;
  subscribe(listener: (state: Snapshot) => void): () => void;
  save(): string;
  reconcile(saved: string): Report | null;
  setPolicy(id: string, policy: Policy): boolean;
  preview(x: number, y: number, width: number, height: number, threshold: number): SnapPreview | null;
  dispose(): void;
}
export function createWorkspace(module?: InitInput): Promise<Workspace>;
