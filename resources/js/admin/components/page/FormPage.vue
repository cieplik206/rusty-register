<!--
    `FormPage`: an edit or create screen — a form whose header carries the back link and the save
    button, then a main column and a side column. The form is the shared `AdminForm`, so field
    errors from the server land on their fields and the save button blocks a second submit.
-->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'

import Button from '../ui/Button.vue'
import PageHeader from './PageHeader.vue'

withDefaults(
    defineProps<{ title: string; action?: string; method?: string; backUrl?: string; saveLabel?: string; enctype?: string }>(),
    { method: 'POST', backUrl: undefined, saveLabel: undefined, enctype: undefined },
)
</script>

<template>
    <Head :title="title" />
    <AdminForm :action="action" :method="method" :enctype="enctype" v-slot="form">
        <PageHeader :title="title" :back-url="backUrl">
            <template #actions>
                <slot name="actions" v-bind="form" />
                <Button type="submit" :loading="form.isSubmitting">{{ saveLabel ?? $t('admin::app.account.edit.save-btn') }}</Button>
            </template>
        </PageHeader>

        <slot name="toolbar" v-bind="form" />
        <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
            <slot v-if="$slots.columns" name="columns" v-bind="form" />
            <div v-else class="flex flex-1 flex-col gap-2 max-xl:flex-auto"><slot v-bind="form" /></div>
            <div v-if="$slots.side" class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full"><slot name="side" v-bind="form" /></div>
        </div>
    </AdminForm>
</template>
