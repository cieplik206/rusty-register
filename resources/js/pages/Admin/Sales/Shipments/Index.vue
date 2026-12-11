<!-- Ported from resources/views/admin/sales/shipments/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.sales.shipments.index.title')" />

        <!-- Page Title -->

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="py-3 text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.sales.shipments.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Export Modal -->
                <DataTableExport :src="$route('admin.sales.shipments.index')" />
    </div>
        </div>

        <DataTable :src="$route('admin.sales.shipments.index')" />
</template>
