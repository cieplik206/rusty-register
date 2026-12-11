<!-- Ported from resources/views/admin/sales/rma/returns/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.all-rma.index.title')" />

        <!-- Title of the page -->

        <div class="flex items-center justify-between gap-16 max-sm:flex-wrap">
            <h1 class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.sales.rma.index.rma-title') }}
    </h1>

            <div class="flex items-center gap-x-2.5">
                <template v-if="$can('sales.rma.requests.create')">
    <a
                        :href="$route('admin.sales.rma.requests.create')"
                        class="primary-button"
                    >
                        {{ $t('admin::app.sales.rma.index.create-rma-title') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.sales.rma.requests.index')" />
</template>
