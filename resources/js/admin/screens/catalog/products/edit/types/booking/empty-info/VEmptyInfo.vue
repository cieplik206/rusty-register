<!-- `v-empty-info`, ported from resources/views/admin/catalog/products/edit/types/booking/empty-info.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VEmptyInfo',
    props: ['type'],
})
</script>

<template>
            <div class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10">
                <img
                    :src="$asset('images/icon-add-product.svg')"
                    class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                >

                <div class="flex flex-col items-center gap-2">
                    <p
                        class="text-base font-semibold text-gray-400"
                        v-if="type == 'event'"
                    >
                        {{ $t('admin::app.catalog.products.edit.types.booking.empty-info.tickets.add') }}
    </p>

                    <p
                        class="text-base font-semibold text-gray-400"
                        v-else
                    >
                        {{ $t('admin::app.catalog.products.edit.types.booking.empty-info.slots.add') }}
    </p>

                    <p class="text-gray-400">
                        {{ $t('admin::app.catalog.products.edit.types.booking.empty-info.slots.description') }}
    </p>
                </div>
            </div>
</template>
