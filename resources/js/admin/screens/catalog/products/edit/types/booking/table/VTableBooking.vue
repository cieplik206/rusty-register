<!-- `v-table-booking`, ported from resources/views/admin/catalog/products/edit/types/booking/table.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $truthy } from '@admin/runtime'
import VSlots from '../slots/VSlots.vue'

export default defineComponent({
    name: 'VTableBooking',
    components: { VSlots },

    props: ['bookingProduct'],

    data() {
        return {
            table_booking: (($truthy($props().bookingProduct) && $truthy($props().bookingProduct?.table_slot))) ? ($props().bookingProduct?.table_slot) : {
                price_type: 'guest',

                guest_limit: 2,

                duration: 45,

                break_time: 15,

                prevent_scheduling_before: 0,

                same_slot_all_days: 1,

                allow_slot_overlap: 0,

                slots: []
            }
        }
    },
})
</script>

<template>
            <!-- Charged Per -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.table.charged-per.title') }}
    </FormLabel>
                <FormControl type="select" name="booking[price_type]" rules="required" v-model="table_booking.price_type" :label="$t('admin::app.catalog.products.edit.types.booking.charged-per.title')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.charged-per.title')">
                    <template v-for="(item, idx1) in $values(['guest', 'table'])" :key="idx1">
    <option :value="item">
                            {{ $t($cat('admin::app.catalog.products.edit.types.booking.table.charged-per.', item)) }}
    </option>
                    </template>
    </FormControl>
                <FormError control-name="booking[price_type]" />
    </FormField>
            <!-- Guest Limit -->
            <FormField class="w-full" v-if="table_booking.price_type == 'table'">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.table.guest-limit') }}
    </FormLabel>
                <FormControl type="text" name="booking[guest_limit]" rules="required|min_value:1" v-model="table_booking.guest_limit" :label="$t('admin::app.catalog.products.edit.types.booking.table.guest-limit')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.table.guest-limit')" />
                <FormError control-name="booking[guest_limit]" />
    </FormField>
            <!-- Guest Capacity -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.table.guest-capacity') }}
    </FormLabel>
                <FormControl type="text" name="booking[qty]" :value="($truthy($page.props.bookingProduct) ? $page.props.bookingProduct?.qty : 0)" rules="required|min_value:1" :label="$t('admin::app.catalog.products.edit.types.booking.table.guest-capacity')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.table.guest-capacity')" />
                <FormError control-name="booking[qty]" />
    </FormField>
            <!-- Slot Duration -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.table.slot-duration') }}
    </FormLabel>
                <FormControl type="text" name="booking[duration]" rules="required|min_value:1" v-model="table_booking.duration" :label="$t('admin::app.catalog.products.edit.types.booking.table.slot-duration')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.table.slot-duration')" />
                <FormError control-name="booking[duration]" />
    </FormField>
            <!-- Break Time -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.table.break-duration') }}
    </FormLabel>
                <FormControl type="text" name="booking[break_time]" rules="required|min_value:1" v-model="table_booking.break_time" :label="$t('admin::app.catalog.products.edit.types.booking.table.break-duration')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.table.break-duration')" />
                <FormError control-name="booking[break_time]" />
    </FormField>
            <!-- Prevent Scheduling Before -->
            <FormField class="w-full">
                <FormLabel>
                    {{ $t('admin::app.catalog.products.edit.types.booking.table.prevent-scheduling-before') }}
    </FormLabel>
                <FormControl type="text" name="booking[prevent_scheduling_before]" v-model="table_booking.prevent_scheduling_before" :label="$t('admin::app.catalog.products.edit.types.booking.table.prevent-scheduling-before')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.table.prevent-scheduling-before')" />
                <FormError control-name="booking[prevent_scheduling_before]" />
    </FormField>
            <!-- Same slot all days -->
            <FormField class="w-full">
                <FormLabel class="required">
                    {{ $t('admin::app.catalog.products.edit.types.booking.table.same-slot-for-all-days.title') }}
    </FormLabel>
                <FormControl type="select" name="booking[same_slot_all_days]`" rules="required" v-model="table_booking.same_slot_all_days" :label="$t('admin::app.catalog.products.edit.types.booking.table.same-slot-for-all-days.title')">
                    <option value="1">
                        {{ $t('admin::app.catalog.products.edit.types.booking.table.same-slot-for-all-days.yes') }}
    </option>

                    <option value="0">
                        {{ $t('admin::app.catalog.products.edit.types.booking.table.same-slot-for-all-days.no') }}
    </option>
                </FormControl>
                <FormError control-name="booking[same_slot_all_days]`" />
    </FormField>
            <!-- Allow Slot Overlap -->
            <FormField class="w-full">
                <FormLabel>
                    {{ $t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.title') }}
    </FormLabel>
                <FormControl type="select" name="booking[allow_slot_overlap]" v-model="table_booking.allow_slot_overlap" :label="$t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.title')">
                    <option value="0">
                        {{ $t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.no') }}
    </option>

                    <option value="1">
                        {{ $t('admin::app.catalog.products.edit.types.booking.allow-slot-overlap.yes') }}
    </option>
                </FormControl>
    </FormField>
            <!-- Slots Vue Component -->
            <v-slots
                :booking-product="table_booking"
                :booking-type="'table_slot'"
                :same-slot-all-days="table_booking.same_slot_all_days"
                :allow-slot-overlap="table_booking.allow_slot_overlap"
                :min-slot-minutes="table_booking.duration"
            >
            </v-slots>
</template>
