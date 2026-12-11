<!-- Ported from resources/views/admin/sales/rma/custom-fields/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.custom-field.index.title')" />

        <!-- Title of the page -->

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <!-- Title -->
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.sales.rma.custom-field.index.title') }}
    </p>

            <!-- Create Button -->
            <div class="flex items-center gap-x-2.5">
                <template v-if="$can('sales.rma.custom-fields.create')">
    <a
                        class="primary-button"
                        :href="$route('admin.sales.rma.custom_fields.create')"
                    >
                        {{ $t('admin::app.sales.rma.custom-field.index.create-btn') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.sales.rma.custom_fields.index')" />
</template>
