<!-- Ported from resources/views/admin/catalog/categories/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.catalog.categories.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.catalog.categories.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">

                <template v-if="$can('catalog.categories.create')">
    <a :href="$route('admin.catalog.categories.create')">
                        <div class="primary-button">
                            {{ $t('admin::app.catalog.categories.index.add-btn') }}
    </div>
                    </a>
                </template>

            </div>
        </div>

        <DataTable :src="$route('admin.catalog.categories.index')" />
</template>
