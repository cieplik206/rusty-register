<script setup lang="ts">
import { ref, watch } from 'vue'
import axios from 'axios'
import { $route, $t } from '@admin/runtime'
import Button from '@admin/components/ui/Button.vue'
import TextInput from '@admin/components/ui/TextInput.vue'
import type { SizeTable } from './types'

const props = defineProps<{ productId: number; table?: SizeTable; locale: string; revision: string }>()
const emit = defineEmits<{ saved: [tables: Record<string, SizeTable>, revision: string]; dirty: []; busy: [value: boolean] }>()
const t = (key: string) => $t('admin::app.catalog.presentation.' + key)
const headers = ref<string[]>([])
const rows = ref<string[][]>([])
const busy = ref(false)
const error = ref('')
const saved = ref(false)
watch(() => props.table, table => {
    headers.value = Array.isArray(table?.headers) && table.headers.length ? [...table.headers] : ['', '']
    rows.value = Array.isArray(table?.rows) && table.rows.length
        ? table.rows.map(row => headers.value.map((_, column) => Array.isArray(row) ? String(row[column] ?? '') : ''))
        : [headers.value.map(() => '')]
}, { immediate: true })
function dirty() { saved.value = false; emit('dirty') }
function addColumn() { headers.value.push(''); rows.value.forEach(row => row.push('')); dirty() }
function removeColumn(i: number) { headers.value.splice(i, 1); rows.value.forEach(row => row.splice(i, 1)); dirty() }
function addRow() { rows.value.push(headers.value.map(() => '')); dirty() }
function removeRow(i: number) { rows.value.splice(i, 1); dirty() }
async function save(clear = false) {
    if (busy.value || (clear && !window.confirm(t('confirm-chart')))) return
    busy.value = true; emit('busy', true); error.value = ''; saved.value = false
    try {
        const { data } = await axios.put($route('admin.catalog.products.size_chart.update', props.productId), {
            locale: props.locale, revision: props.revision, chart: clear ? null : { headers: headers.value, rows: rows.value },
        }, { headers: { Accept: 'application/json' } })
        emit('saved', data.tables, data.revision); saved.value = true
    } catch (e) {
        error.value = (axios.isAxiosError(e) && e.response?.data?.message) || t('failure')
    } finally { busy.value = false; emit('busy', false) }
}
</script>

<template>
    <form class="box-shadow grid gap-3 rounded bg-white p-4 dark:bg-gray-900" @submit.prevent="save()">
        <h2 class="text-lg font-semibold">{{ t('size-chart') }}</h2>
        <fieldset :disabled="busy" class="min-w-0 overflow-x-auto">
            <table class="w-full border-separate border-spacing-2 text-start">
                <thead><tr><th v-for="(_, c) in headers" :key="c" scope="col">
                    <TextInput v-model="headers[c]" required :aria-label="t('column') + ' ' + (c+1)" @input="dirty" />
                    <Button v-if="headers.length > 1" variant="transparent" @click="removeColumn(c)">{{ t('remove-column') }}</Button>
                </th><th></th></tr></thead>
                <tbody><tr v-for="(row, i) in rows" :key="i">
                    <td v-for="(_, c) in headers" :key="c"><TextInput v-model="row[c]" :aria-label="(headers[c] || t('column')) + ' · ' + (i+1)" @input="dirty" /></td>
                    <td><Button v-if="rows.length > 1" variant="transparent" @click="removeRow(i)">{{ t('remove-row') }}</Button></td>
                </tr></tbody>
            </table>
            <div class="flex gap-2"><Button variant="secondary" @click="addColumn">{{ t('add-column') }}</Button>
                <Button variant="secondary" @click="addRow">{{ t('add-row') }}</Button></div>
        </fieldset>
        <p v-if="error" role="alert" class="text-red-600">{{ error }}</p>
        <p v-if="saved" role="status">{{ t('saved') }}</p>
        <div class="flex gap-2"><Button type="submit" :loading="busy">{{ t('save-chart') }}</Button>
            <Button v-if="table" variant="danger" :disabled="busy" @click="save(true)">{{ t('delete-chart') }}</Button>
        </div>
    </form>
</template>
