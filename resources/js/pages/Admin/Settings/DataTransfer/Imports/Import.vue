<!-- Ported from resources/views/admin/settings/data-transfer/imports/import.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VImport from '../../../../../admin/screens/settings/data-transfer/imports/import/VImport.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.data-transfer.imports.import.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.settings.data-transfer.imports.import.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Back Button -->
                <a
                    :href="$route('admin.settings.data_transfer.imports.index')"
                    class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                >
                    {{ $t('admin::app.settings.data-transfer.imports.import.back-btn') }}
    </a>

                <!-- Save Button -->
                <a
                    :href="$route('admin.settings.data_transfer.imports.edit', $page.props.import?.id)"
                    class="primary-button"
                >
                    {{ $t('admin::app.settings.data-transfer.imports.import.edit-btn') }}
    </a>
            </div>
        </div>

        <template v-if="!$truthy((($page.props.import?.action == 'delete'))) && $truthy($page.props.hasImagePhase)"></template><template v-if="$truthy($page.props.hasLinkPhase)"></template><template v-if="$truthy($page.props.hasIndexPhase)"></template><template v-if="(!$truthy((($page.props.import?.action == 'delete'))) && $truthy($page.props.hasImagePhase) ? ({ 'pending': 0, 'validating': 0, 'validated': 1, 'downloading': ($len(($add(([$t($cat(('admin::app.settings.data-transfer.imports.import.'), 'step-validate'))]), [$t($cat(('admin::app.settings.data-transfer.imports.import.'), 'step-download'))]))) - 1) }) : ({ 'pending': 0, 'validating': 0, 'validated': 1 }))?.downloading !== undefined"></template><template v-else></template>
        <!-- Import Vue Component -->
        <v-import />
</template>
