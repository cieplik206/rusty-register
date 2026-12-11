<script setup lang="ts">
import { ref, watch } from 'vue'
import axios from 'axios'
import { $route, $t } from '@admin/runtime'
import Button from '@admin/components/ui/Button.vue'
import TextInput from '@admin/components/ui/TextInput.vue'
import type { Family } from './types'

const props = defineProps<{ product: { id: number; sku: string }; family: Family | null; revision: string; locale: string }>()
const emit = defineEmits<{ saved: [family: Family | null, revision: string]; dirty: []; busy: [value: boolean] }>()
const t = (key: string) => $t('admin::app.catalog.presentation.' + key)
const axis = ref('')
const rows = ref<{ key: number; sku: string; label: string; anchor: boolean }[]>([])
let seq = 0
const busy = ref(false)
const error = ref('')
const saved = ref(false)
watch(() => props.family, family => {
    axis.value = family?.labels[props.locale] ?? ''
    rows.value = family?.members.map(m => ({ key: seq++, sku: m.sku, anchor: m.product_id === props.product.id, label: m.labels[props.locale] ?? '' }))
        ?? [{ key: seq++, sku: props.product.sku, anchor: true, label: '' }]
}, { immediate: true })

function dirty() { saved.value = false; emit('dirty') }
function add() { rows.value.push({key: seq++, sku: '', anchor: false, label: ''}); dirty() }
function remove(i: number) { rows.value.splice(i, 1); dirty() }
function move(i: number, step: number) { rows.value.splice(i + step, 0, rows.value.splice(i, 1)[0]); dirty() }
async function save(clear = false) {
    if (busy.value || (clear && !window.confirm(t('confirm-family')))) return
    busy.value = true; emit('busy', true); error.value = ''; saved.value = false
    try {
        const { data } = await axios.put($route('admin.catalog.products.card_family.update', props.product.id), {
            revision: props.revision, locale: props.locale, label: axis.value,
            members: clear ? [] : rows.value.map(({sku, label}) => ({sku, label})),
        }, { headers: { Accept: 'application/json' } })
        emit('saved', data.family, data.revision)
        saved.value = true
    } catch (e) {
        error.value = (axios.isAxiosError(e) && e.response?.data?.message) || t('failure')
    } finally { busy.value = false; emit('busy', false) }
}
</script>

<template>
    <form class="box-shadow grid gap-3 rounded bg-white p-4 dark:bg-gray-900" @submit.prevent="save()">
        <h2 class="text-lg font-semibold">{{ t('family') }}</h2>
        <label>{{ t('axis') }}<TextInput v-model="axis" maxlength="255" @input="dirty" /></label>
        <fieldset :disabled="busy" class="grid gap-2">
            <legend class="mb-1 font-medium">{{ t('members') }}</legend>
            <div v-for="(row, i) in rows" :key="row.key" class="flex flex-wrap items-end gap-2">
                <label class="grow">SKU<TextInput v-model="row.sku" required :readonly="row.anchor" @input="dirty" /></label>
                <label class="grow">{{ t('member-label') }}<TextInput v-model="row.label" maxlength="255" @input="dirty" /></label>
                <Button variant="secondary" :aria-label="t('up')" :disabled="i === 0" @click="move(i,-1)">↑</Button>
                <Button variant="secondary" :aria-label="t('down')" :disabled="i === rows.length-1" @click="move(i,1)">↓</Button>
                <Button variant="transparent" :disabled="row.anchor" @click="remove(i)">{{ t('remove') }}</Button>
            </div>
            <div><Button variant="secondary" @click="add">{{ t('add-member') }}</Button></div>
        </fieldset>
        <p v-if="error" role="alert" class="text-red-600">{{ error }}</p>
        <p v-if="saved" role="status">{{ t('saved') }}</p>
        <div class="flex gap-2">
            <Button type="submit" :loading="busy" :disabled="rows.length < 2">{{ t('save-family') }}</Button>
            <Button v-if="family" variant="danger" :disabled="busy" @click="save(true)">{{ t('delete-family') }}</Button>
        </div>
    </form>
</template>
