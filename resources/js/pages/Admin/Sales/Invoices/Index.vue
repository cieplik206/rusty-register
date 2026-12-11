<!-- Ported from resources/views/admin/sales/invoices/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.sales.invoices.index.title')" />

        <!-- Page Title -->

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="py-3 text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.sales.invoices.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Export Modal -->
                <DataTableExport :src="$route('admin.sales.invoices.index')" />
    </div>
        </div>

        <DataTable :src="$route('admin.sales.invoices.index')" />
</template>
