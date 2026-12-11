<!--
    `DataTable`: a plain table of rows the page already has, for add-ons and small lists (the
    server-driven grid with filters and pagination is the global `DataTable` Blade replacement).
    It shows `empty` when there are no rows and a busy state while `loading`.
-->
<script setup lang="ts" generic="Row extends Record<string, unknown>">
import { TABLE_CLASS } from './variants'

export type Column = { key: string; label: string; align?: 'start' | 'end' }

withDefaults(defineProps<{ columns: Column[]; rows: Row[]; empty?: string; loading?: boolean; caption?: string }>(), {
    empty: '—',
    loading: false,
    caption: undefined,
})
</script>

<template>
    <div class="overflow-x-auto" :aria-busy="loading ? 'true' : undefined">
        <table :class="TABLE_CLASS.table">
            <caption v-if="caption" class="sr-only">{{ caption }}</caption>
            <thead :class="TABLE_CLASS.head">
                <tr>
                    <th v-for="column in columns" :key="column.key" scope="col" :class="[TABLE_CLASS.th, column.align === 'end' ? 'text-end' : 'text-start']">
                        {{ column.label }}
                    </th>
                </tr>
            </thead>
            <tbody>
                <tr v-if="!rows.length && !loading">
                    <td :colspan="columns.length" :class="TABLE_CLASS.empty">{{ empty }}</td>
                </tr>
                <tr v-for="(row, index) in rows" :key="(row.id as string | number | undefined) ?? index" :class="TABLE_CLASS.row">
                    <td v-for="column in columns" :key="column.key" :class="[TABLE_CLASS.td, column.align === 'end' ? 'text-end' : 'text-start']">
                        <slot :name="`cell-${column.key}`" :row="row" :value="row[column.key]">{{ row[column.key] }}</slot>
                    </td>
                </tr>
            </tbody>
        </table>
    </div>
</template>
