<!-- `v-slot-item`, ported from resources/views/admin/catalog/products/edit/types/booking/slots.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VSlotItem',
    props: ['index', 'controlName', 'slotItem'],

    methods: {
        remove() {
            this.$emit('onRemoveSlot', this.slotItem)
        },
    }
})
</script>

<template>
            <div class="grid gap-1">
                <div
                    class="flex gap-2.5"
                    :index="index"
                >
                    <!-- From -->
                    <input
                        type="hidden"
                        :name="controlName + '[id]'"
                    />

                    <!-- From -->
                    <FormField class="w-full mb-0!">
                        <FormLabel class="hidden">
                            {{ $t('admin::app.catalog.products.edit.types.booking.slots.modal.slot.from') }}
    </FormLabel>
                        <FormControl type="time" :id="controlName + '[from]'" :name="controlName + '[from]'" rules="required" :label="$t('admin::app.catalog.products.edit.types.booking.slots.modal.slot.from')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.slots.modal.slot.from')" @input="slotItem.error = ''" />
                        <FormError :control-name="controlName + '[from]'" />
    </FormField>
                    <!-- To -->
                    <FormField class="w-full mb-0!">
                        <FormLabel class="hidden">
                            {{ $t('admin::app.catalog.products.edit.types.booking.slots.modal.slot.to') }}
    </FormLabel>
                        <FormControl type="time" :id="controlName + '[to]'" :name="controlName + '[to]'" rules="required" :label="$t('admin::app.catalog.products.edit.types.booking.slots.modal.slot.to')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.slots.modal.slot.to')" @input="slotItem.error = ''" />
                        <!-- Form Avoiding object value in last input field -->
                        <FormControl type="hidden" />
                        <FormError :control-name="controlName + '[to]'" />
    </FormField>
                    <!-- Delete Icon -->
                    <div
                        class="icon-delete w-fit cursor-pointer p-1.5 text-2xl transition-all"
                        @click="remove"
                    >
                    </div>
                </div>

                <p
                    v-if="slotItem.error"
                    class="text-xs italic text-red-600"
                    v-text="slotItem.error"
                >
                </p>
            </div>
</template>
