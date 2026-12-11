<!-- `v-booking-information`, ported from resources/views/admin/catalog/products/edit/types/booking.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $truthy } from '@admin/runtime'

export default defineComponent({
    name: 'VBookingInformation',
    data() {
        return {
            is_new: ($props().bookingProduct) ? false : true,

            booking: ($props().bookingProduct) ? ($props().bookingProduct) : {

                type: 'default',

                location: '',

                qty: 0,

                available_every_week: 0,

                availableEveryWeekSwatch: true,

                available_from: '',

                available_to: '',

                allow_cancellation: 1
            }
        }
    },

    created() {
        const fromRaw = `${($truthy($props().bookingProduct) && $truthy($props().bookingProduct?.available_from) ? $props().bookingProduct?.available_from_formatted : '')}`;
        const toRaw = `${($truthy($props().bookingProduct) && $truthy($props().bookingProduct?.available_to) ? $props().bookingProduct?.available_to_formatted : '')}`;

        if (this.booking.type === 'event') {
            this.booking.available_from = fromRaw;
            this.booking.available_to = toRaw;
        } else {
            this.booking.available_from = fromRaw ? fromRaw.substring(0, 10) : '';
            this.booking.available_to = toRaw ? toRaw.substring(0, 10) : '';
        }
    },

    watch: {
        'booking.type'(newType, oldType) {
            if (oldType === 'event' && newType !== 'event') {
                if (this.booking.available_from) {
                    this.booking.available_from = String(this.booking.available_from).substring(0, 10);
                }

                if (this.booking.available_to) {
                    this.booking.available_to = String(this.booking.available_to).substring(0, 10);
                }
            }
        },
    }
})
</script>

<template>
            <div class="box-shadow relative rounded-sm bg-white p-4 dark:bg-gray-900">
                <!-- Booking Type -->
                <FormField class="w-full">
                    <FormLabel class="required">
                        {{ $t('admin::app.catalog.products.edit.types.booking.title') }}
    </FormLabel>
                    <FormControl class="hidden" name="booking[type]" :value="booking.type" />
                    <FormControl type="select" name="booking[type]" rules="required" :value="booking.type" v-model="booking.type" :label="$t('admin::app.catalog.products.edit.types.booking.title')" :disabled="! is_new">
                        <template v-for="(item, idx1) in $values(['default', 'appointment', 'event', 'rental', 'table'])" :key="idx1">
    <option :value="item">{{ $t('admin::app.catalog.products.edit.types.booking.type.' + item) }}</option>
                        </template>
    </FormControl>
                    <FormError control-name="booking[type]" />
    </FormField>
                <!-- Location -->
                <FormField class="w-full">
                    <FormLabel class="required">
                        {{ $t('admin::app.catalog.products.edit.types.booking.location') }}
    </FormLabel>
                    <FormControl type="text" rules="required" name="booking[location]" v-model="booking.location" :label="$t('admin::app.catalog.products.edit.types.booking.location')" />
                    <FormError control-name="booking[location]" />
    </FormField>
                <!-- QTY -->
                <FormField class="w-full" v-if="booking.type == 'default'
                        || booking.type == 'appointment'
                        || booking.type == 'rental'">
                    <FormLabel class="required">
                        {{ $t('admin::app.catalog.products.edit.types.booking.qty') }}
    </FormLabel>
                    <FormControl type="text" name="booking[qty]" rules="required|numeric|min:0" v-model="booking.qty" :label="$t('admin::app.catalog.products.edit.types.booking.qty')" />
                    <FormError control-name="booking[qty]" />
    </FormField>
                <!-- Available Every Week -->
                <FormField class="w-full" v-if="booking.type != 'event' && booking.type != 'default'">
                    <FormLabel class="required">
                        {{ $t('admin::app.catalog.products.edit.types.booking.available-every-week.title') }}
    </FormLabel>
                    <FormControl type="select" name="booking[available_every_week]" rules="required" v-model="booking.available_every_week" :label="$t('admin::app.catalog.products.edit.types.booking.available-every-week.title')" @change="booking.availableEveryWeekSwatch= ! booking.availableEveryWeekSwatch">
                        <option value="1">
                            {{ $t('admin::app.catalog.products.edit.types.booking.available-every-week.yes') }}
    </option>

                        <option value="0">
                            {{ $t('admin::app.catalog.products.edit.types.booking.available-every-week.no') }}
    </option>
                    </FormControl>
                    <FormError control-name="booking[available_every_week]" />
    </FormField>
                <div
                    class="flex gap-2.5"
                    v-if="! parseInt(booking.available_every_week)"
                >
                    <!-- Available From  -->
                    <FormField class="w-full">
                        <FormLabel class="required">
                            {{ $t('admin::app.catalog.products.edit.types.booking.available-from') }}
    </FormLabel>

                        <template v-if="booking.type == 'event'">
                            <FormControl type="datetime" name="booking[available_from]" :rules="$cat('required|after:', ($page.props.bookingDateMin))" v-model="booking.available_from" :label="$t('admin::app.catalog.products.edit.types.booking.available-from')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.available-from')" />
    </template>

                        <template v-else>
                            <FormControl type="date" name="booking[available_from]" :rules="$cat('required|after:', ($page.props.bookingDateMin))" v-model="booking.available_from" :label="$t('admin::app.catalog.products.edit.types.booking.available-from')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.available-from')" />
    </template>

                        <FormError control-name="booking[available_from]" />
    </FormField>
                    <!-- Available To -->
                    <FormField class="w-full">
                        <FormLabel class="required">
                            {{ $t('admin::app.catalog.products.edit.types.booking.available-to') }}
    </FormLabel>
                        <template v-if="booking.type == 'event'">
                            <FormControl type="datetime" name="booking[available_to]" :rules="'required|after:' + booking.available_from" v-model="booking.available_to" :label="$t('admin::app.catalog.products.edit.types.booking.available-to')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.available-to')" />
    </template>

                        <template v-else>
                            <FormControl type="date" name="booking[available_to]" :rules="'required|after_or_equal:' + booking.available_from" v-model="booking.available_to" :label="$t('admin::app.catalog.products.edit.types.booking.available-to')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.available-to')" />
    </template>

                        <FormError control-name="booking[available_to]" />
    </FormField>
    </div>

                <!-- Allow Cancellation -->
                <FormField class="w-full">
                    <FormLabel>
                        {{ $t('admin::app.catalog.products.edit.types.booking.allow-cancellation.title') }}
    </FormLabel>
                    <FormControl type="select" name="booking[allow_cancellation]" v-model="booking.allow_cancellation" :label="$t('admin::app.catalog.products.edit.types.booking.allow-cancellation.title')">
                        <option value="1">
                            {{ $t('admin::app.catalog.products.edit.types.booking.allow-cancellation.yes') }}
    </option>

                        <option value="0">
                            {{ $t('admin::app.catalog.products.edit.types.booking.allow-cancellation.no') }}
    </option>
                    </FormControl>
    </FormField>

                <template v-for="(type, idx1) in $values((['default', 'appointment', 'event', 'rental', 'table']))" :key="idx1">
    <template v-if="booking.type === `${type}`">
                        <component :is="$include($cat('admin.catalog.products.edit.types.booking.', type))" :scope="{ bookingTypes: (['default', 'appointment', 'event', 'rental', 'table']), dateMin: ($page.props.bookingDateMin), type }" />
    </template>
                </template>
    </div>
</template>
