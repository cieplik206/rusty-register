/**
 * The look of every shared control, defined once. `FormControl`, `TextInput`, `Select`,
 * `Button`, `Badge` and the declarative sections read their classes from here, so changing a
 * variant here changes it in lists, forms, dialogs and add-on sections alike. Colours, radii and
 * heights come from the theme's variables (see `resources/css/admin/theme.css`).
 */

export const INPUT_CLASS =
    'w-full rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400'

export const INPUT_ERROR_CLASS = 'border border-red-600! hover:border-red-600'

export const SELECT_CLASS =
    'custom-select w-full rounded-md border bg-white px-3 py-2.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400'

export const LABEL_CLASS = 'mb-1.5 flex items-center gap-1 text-xs font-medium text-gray-800 dark:text-white'

export const ERROR_CLASS = 'mt-1 text-xs italic text-red-600'

export type ButtonVariant = 'primary' | 'secondary' | 'transparent' | 'danger'

export const BUTTON_CLASS: Record<ButtonVariant, string> = {
    primary: 'primary-button',
    secondary: 'secondary-button',
    transparent: 'transparent-button',
    danger: 'primary-button bg-danger! border-danger!',
}

export type Tone = 'neutral' | 'success' | 'warning' | 'danger' | 'info'

export const BADGE_CLASS: Record<Tone, string> = {
    neutral: 'bg-gray-100 text-gray-800 dark:bg-gray-800 dark:text-gray-100',
    success: 'bg-success-soft text-success',
    warning: 'bg-warning-soft text-gray-800',
    danger: 'bg-danger-soft text-danger',
    info: 'bg-info-soft text-info',
}

/** The card a section, a detail panel or a form group sits on. */
export const CARD_CLASS = 'box-shadow rounded-sm bg-white p-4 dark:bg-gray-900'

export const CARD_TITLE_CLASS = 'mb-4 text-base font-semibold text-gray-800 dark:text-white'

/** A dialog's panel, header, body and footer. */
export const DIALOG_CLASS = {
    overlay: 'fixed inset-0 z-80 bg-overlay',
    panel: 'box-shadow relative z-10 w-full max-w-142 rounded-lg bg-white dark:bg-gray-900 max-md:w-9/10',
    header: 'flex items-center justify-between gap-2.5 border-b px-4 py-3 text-lg font-bold text-gray-800 dark:border-gray-800 dark:text-white',
    body: 'px-4 py-3 text-gray-600 dark:text-gray-300',
    footer: 'flex justify-end gap-2.5 border-t px-4 py-2.5 dark:border-gray-800',
}

export const TABLE_CLASS = {
    table: 'w-full text-left text-sm',
    head: 'bg-gray-50 text-gray-600 dark:bg-gray-900 dark:text-gray-300',
    th: 'px-4 py-2.5 font-semibold',
    row: 'border-b dark:border-gray-800',
    td: 'px-4 py-2.5 text-gray-600 dark:text-gray-300',
    empty: 'px-4 py-6 text-center text-gray-600 dark:text-gray-300',
}

export const BADGE_BASE = 'inline-flex max-w-max items-center rounded-full px-1.5 py-px text-xs font-semibold'
