// Prop types of the CAUI wrapper components in this folder.
//
// They live in a plain .ts module so `index.ts` can re-export them: `tsc` only knows the
// ambient `*.svelte` declaration (a default export), not types declared inside a
// component's `<script module>` block. The components re-export these for direct imports.

export type ButtonVariant =
  | 'primary'
  | 'secondary'
  | 'outline'
  | 'ghost'
  | 'brand'
  | 'neutral'
  | 'info'
  | 'success'
  | 'warning'
  | 'danger';
export type ButtonSize = 'sm' | 'md' | 'lg' | 'icon';

export type BadgeVariant =
  | 'primary'
  | 'secondary'
  | 'outline'
  | 'ghost'
  | 'brand'
  | 'neutral'
  | 'info'
  | 'success'
  | 'warning'
  | 'danger';
export type BadgeSize = 'xs' | 'sm' | 'md';

export interface Column<T = unknown> {
  key: string;
  label: string;
  sortable?: boolean;
  align?: 'left' | 'center' | 'right';
  width?: string;
}

export type AlertVariant = 'neutral' | 'info' | 'success' | 'warning' | 'danger' | 'error';

export type IconName =
  | 'terminal'
  | 'server'
  | 'cpu'
  | 'shield'
  | 'sparkles'
  | 'settings'
  | 'code'
  | 'folder'
  | 'file'
  | 'search'
  | 'chevron-down'
  | 'chevron-right'
  | 'check'
  | 'x'
  | 'refresh'
  | 'user'
  | 'globe'
  | 'moon'
  | 'sun'
  | 'palette'
  | 'zap'
  | 'database'
  | 'info'
  | 'alert'
  | 'lock'
  | 'copy'
  | 'logout'
  | 'calendar'
  | 'upload'
  | 'download'
  | 'plus'
  | 'minus'
  | 'chevron-left'
  | 'chevron-up'
  | 'trash'
  | 'edit'
  | 'filter'
  | 'loader';

export type BrandAccent = string;
