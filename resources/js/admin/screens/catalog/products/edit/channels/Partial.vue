<!-- Ported from resources/views/admin/catalog/products/edit/channels.html -->
<script setup lang="ts">
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <template v-if="!$truthy(partialScope.product?.parent_id)">
    <template v-if="$len(partialScope.channels) == 1">
    <input type="hidden" name="channels[]" :value="$first(partialScope.channels)?.id">
        </template><template v-else>

            <!-- Panel -->
            <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                <!-- Panel Header -->
                <p class="mb-4 flex justify-between text-base font-semibold text-gray-800 dark:text-white">
                    {{ $t('admin::app.catalog.products.edit.channels.title') }}
    </p>

                <!-- Panel Content -->
                <div class="text-sm text-gray-600 dark:text-gray-300">

                    <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5 last:mb-0!">
                            <FormControl type="checkbox" :id="$cat('channels_', channel?.id)" name="channels[]" rules="required" :value="channel?.id" :for="$cat('channels_', channel?.id)" :label="$t('admin::app.catalog.products.edit.channels.title')" :checked="$in(channel?.id, (($old('channels') ?? $list($map(partialScope.product?.channels, { attribute: 'id' })))))" />
                            <label
                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                :for="`channels_${channel?.id}`"

                            >
                                {{ channel?.name }}
                            </label>
                        </FormField>
    </template>
                    <FormError control-name="channels[]" />
    </div>

            </div>

        </template></template>
</template>
