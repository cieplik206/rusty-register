<!-- Ported from resources/views/admin/configuration/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VConfigurationSearch from '../../../admin/screens/configuration/index/VConfigurationSearch.vue'
</script>

<template>
    <Head :title="$t('admin::app.configuration.index.title')" />

        <!-- Title -->

        <!-- Heading -->
        <div class="mb-7 flex items-center justify-between">
            <p class="py-3 text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.configuration.index.title') }}
    </p>

            <!-- Configuration Search Bar Vue Component -->
            <v-configuration-search />
        </div>

        <!-- Page Content -->
        <div class="grid gap-y-8">
            <template v-for="(item, idx1) in $values($systemConfig()?.getItems?.())" :key="idx1">
    <div>
                    <div class="grid gap-1">
                        <!-- Title -->
                        <p class="font-semibold text-gray-600 dark:text-gray-300">
                            {{ item?.getName?.() }}
                        </p>

                        <!-- Info -->
                        <p class="text-gray-600 dark:text-gray-300">
                            {{ item?.getInfo?.() }}
                        </p>
                    </div>

                    <div class="box-shadow max-1580:grid-cols-3 mt-2 grid grid-cols-4 justify-between gap-12 rounded-sm bg-white p-4 dark:bg-gray-900 max-xl:grid-cols-2 max-sm:grid-cols-1">
                        <!-- Menu Cards -->
                        <template v-for="([key, child], idx2) in $entries(item?.getChildren?.())" :key="idx2">
    <a
                                class="flex max-w-90 items-center gap-2 rounded-lg p-2 transition-all hover:bg-gray-100 dark:hover:bg-gray-950"
                                :href="$route('admin.configuration.index', $cat(item?.getKey?.(), '/', key))"
                            >
                                <template v-if="$truthy((child?.getIcon?.()))">
    <img
                                        class="h-15 w-15 dark:mix-blend-exclusion dark:invert"
                                        :src="$asset($cat('images/', (child?.getIcon?.())))"
                                    >
                                </template>
                                <template v-if="$truthy((child?.getIconClass?.()))">
    <span :class="(child?.getIconClass?.())"></span>
                                </template>
                                <div class="grid">
                                    <p class="mb-1.5 text-base font-semibold text-gray-800 dark:text-white">
                                        {{ child?.getName?.() }}
                                    </p>

                                    <p class="text-xs text-gray-600 dark:text-gray-300">
                                        {{ child?.getInfo?.() }}
                                    </p>
                                </div>
                            </a>
                        </template>
    </div>
                </div>
            </template>
    </div>
</template>
