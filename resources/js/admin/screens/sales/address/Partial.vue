<!-- Ported from resources/views/admin/sales/address.html -->
<script setup lang="ts">
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <div class="flex flex-col">
        <p
            class="font-semibold leading-6 text-gray-800 dark:text-white"

        >
            {{ partialScope.address?.company_name }}
        </p>

        <p
            class="font-semibold leading-6 text-gray-800 dark:text-white"

        >
            {{ partialScope.address?.name }}
        </p>

        <template v-if="$truthy(partialScope.address?.vat_id)">
    <p
                class="font-semibold leading-6 text-gray-800 dark:text-white"

            >
                {{ partialScope.address?.vat_id }}
            </p>
        </template>
        <p
            class="leading-6! text-gray-600 dark:text-gray-300"

        >
            {{ partialScope.address?.address }}<br>

            {{ partialScope.address?.city }}<br>

            {{ partialScope.address?.state }}<br>

            {{ $core.countryName(partialScope.address?.country) }} <template v-if="$truthy(partialScope.address?.postcode)"> ({{ partialScope.address?.postcode }}) </template><br>

            {{ $t('admin::app.sales.orders.view.contact') }} : {{ partialScope.address?.phone }}
        </p>
    </div>
</template>
