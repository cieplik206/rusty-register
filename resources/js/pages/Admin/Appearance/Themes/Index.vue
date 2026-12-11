<!-- Ported from resources/views/admin/appearance/themes/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VAppearanceThemes from '../../../../admin/screens/appearance/themes/index/VAppearanceThemes.vue'
</script>

<template>
    <Head :title="$t('admin::app.appearance.themes.index.title')" />

        <!-- Page Header -->
        <div class="grid gap-1.5">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.appearance.themes.index.title') }}
    </p>

            <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                {{ $t('admin::app.appearance.themes.index.info') }}
    </p>
        </div>

        <v-appearance-themes
            :themes="($page.props.themes)"
            :channels="($page.props.channels)"
         />
</template>
