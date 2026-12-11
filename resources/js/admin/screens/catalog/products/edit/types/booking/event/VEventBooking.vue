<!-- `v-event-booking`, ported from resources/views/admin/catalog/products/edit/types/booking/event.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $props, $truthy } from '@admin/runtime'
import VEmptyInfo from '../empty-info/VEmptyInfo.vue'

export default defineComponent({
    name: 'VEventBooking',
    components: { VEmptyInfo },

    data() {
        return {
            ticketItem: {},
            tickets: $props().bookingProduct?.event_tickets ?? [],

            optionRowCount: 0,

            currentLocaleCode: ($core.getCurrentLocale()?.code),
        }
    },

    methods: {
        store(params) {
            if (! params.id) {
                    this.optionRowCount++;

                    params.id = 'option_' + this.optionRowCount;
                }

                let foundIndex = this.tickets.findIndex(item => item.id === params.id);

                if (foundIndex !== -1) {
                    this.tickets[foundIndex] = {
                        ...this.tickets[foundIndex],
                        ...params
                    };
                } else {
                    this.tickets.push(params);
                }

            this.toggle();
        },

        add() {
            this.ticketItem = {
                name: '',
                price: '',
                qty: '',
                description: '',
                special_price: '',
                special_price_from: '',
                special_price_to: ''
            };

            this.toggle();
        },

        remove(id) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    this.tickets = this.tickets.filter(option => option.id !== id);
                },
            });
        },

        toggle() {
            this.$refs.drawerForm.toggle();
        },
    }
})
</script>

<template>
            <!-- Tickets Component -->
            <div class="flex items-center justify-between gap-5 py-2">
                <div class="flex flex-col gap-2">
                    <p class="text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.catalog.products.edit.types.booking.event.title') }}
    </p>
                </div>

                <!-- Add Ticket Button -->
                <div class="flex items-center gap-x-1">
                    <div
                        class="secondary-button"
                        @click="add"
                    >
                        {{ $t('admin::app.catalog.products.edit.types.booking.event.add') }}
    </div>
                </div>
            </div>

             <!-- Table Information -->
             <div class="overflow-x-auto">
                <template
                    v-if="tickets?.length"
                    v-for="(element, index) in tickets"
                >
                    <div class="border-b border-slate-300 last:border-b-0 dark:border-gray-800">
                        <div class="my-2.5 flex justify-between gap-2.5">
                            <div class="grid place-content-start gap-1">
                                <!-- Hidden Inputs -->
                                <input
                                    type="hidden"
                                    :name="'booking[tickets][ticket_' + index + '][' + currentLocaleCode + '][name]'"
                                    :value="element.name"
                                />

                                <input
                                    type="hidden"
                                    :name="'booking[tickets][ticket_' + index + '][qty]'"
                                    :value="element.qty"
                                />

                                <input
                                    type="hidden"
                                    :name="'booking[tickets][ticket_' + index + '][price]'"
                                    :value="element.price"
                                />

                                <input
                                    type="hidden"
                                    :name="'booking[tickets][ticket_' + index + '][special_price]'"
                                    :value="element.special_price"
                                />

                                <input
                                    type="hidden"
                                    :name="'booking[tickets][ticket_' + index + '][special_price_from]'"
                                    :value="element.special_price_from"
                                />

                                <input
                                    type="hidden"
                                    :name="'booking[tickets][ticket_' + index + '][special_price_to]'"
                                    :value="element.special_price_to"
                                />

                                <input
                                    type="hidden"
                                    :name="'booking[tickets][ticket_' + index + '][' + currentLocaleCode + '][description]'"
                                    :value="element.description"
                                />

                                <!-- Name-->
                                <p
                                    class="text-base dark:text-gray-300"
                                    v-text="element.name"
                                >
                                </p>

                                <p class="flex gap-2">
                                    <!-- Price -->
                                    <span
                                        class="text-sm font-normal dark:text-gray-300"
                                        v-if="element.price"
                                    >
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.price') }} - {{ element.price }},
                                    </span>

                                    <!-- Special Price -->
                                    <span
                                        class="text-sm font-normal dark:text-gray-300"
                                        v-if="element.special_price"
                                    >
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.special-price') }} - {{ element.special_price }},
                                    </span>

                                     <!-- Qty -->
                                    <span class="text-sm font-normal dark:text-gray-300">
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.qty') }} - {{ element.qty }}
                                    </span>
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    <!-- Valid From -->
                                    <span
                                        class="text-sm text-gray-600 dark:text-gray-300"
                                        v-if="element.special_price_from"
                                    >
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.special-price-from') }} - {{ element.special_price_from }},
                                    </span>

                                    <!-- Valid Until -->
                                    <span
                                        class="text-sm text-gray-600 dark:text-gray-300"
                                        v-if="element.special_price_to"
                                    >
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.special-price-to') }} - {{ element.special_price_to }}
                                    </span>
                                </p>

                                <!-- Description -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.catalog.products.edit.types.booking.event.description') }} - {{ element.description }}
                                </p>
                            </div>

                            <!-- Actions -->
                            <div class="flex place-content-start gap-x-5 text-right">
                                <p
                                    class="cursor-pointer text-blue-600 transition-all hover:underline"
                                    @click="ticketItem=element;toggle()"
                                >
                                    {{ $t('admin::app.catalog.products.edit.types.booking.event.edit') }}
    </p>

                                <p
                                    class="cursor-pointer text-red-600 transition-all hover:underline"
                                    @click="remove(element.id)"
                                >
                                    {{ $t('admin::app.catalog.products.edit.types.booking.event.delete') }}
    </p>
                            </div>
                        </div>
                    </div>
                </template>

                <!-- For Empty Illustration -->
                <div v-else>
                    <v-empty-info type="event"></v-empty-info>
                </div>
            </div>

            <!-- Add Drawer Form -->
            <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modelForm">
                <form @submit.prevent="handleSubmit($event, store)">
                    <Drawer ref="drawerForm" :slot-attrs="{ 'content': { 'class': 'px-4' } }"><template #header>
                            <div class="flex items-center justify-between">
                                <p
                                    class="my-2.5 text-xl font-medium dark:text-white"
                                    v-text="this.ticketItem.id
                                        ? `${$t('admin::app.catalog.products.edit.types.booking.event.modal.edit')}`
                                        : `${$t('admin::app.catalog.products.edit.types.booking.event.add')}`"
                                >
                                </p>

                                <div class="ltr:mr-11 rtl:ml-11">
                                    <button
                                        type="submit"
                                        class="primary-button"
                                    >
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.modal.save') }}
    </button>
                                </div>
                            </div>
                        </template><template #content>
                            <div class="grid grid-cols-2 gap-4">
                                <!-- ID -->
                                <FormControl type="hidden" name="id" :value="ticketItem.id" />
                                <!-- Name -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.name') }}
    </FormLabel>
                                    <FormControl type="text" name="name" rules="required" v-model="ticketItem.name" :label="$t('admin::app.catalog.products.edit.types.booking.event.name')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.event.name')" />
                                    <FormError control-name="name" />
    </FormField>
                                <!-- Quantity -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.qty') }}
    </FormLabel>
                                    <FormControl type="text" name="qty" rules="required|min_value:0" v-model="ticketItem.qty" :label="$t('admin::app.catalog.products.edit.types.booking.event.qty')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.event.qty')" />
                                    <FormError control-name="qty" />
    </FormField>
    </div>

                            <div class="grid grid-cols-2 gap-4">
                                <!-- Price -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.price') }}
    </FormLabel>
                                    <FormControl type="text" name="price" rules="required" v-model="ticketItem.price" :label="$t('admin::app.catalog.products.edit.types.booking.event.price')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.event.price')" />
                                    <FormError control-name="price" />
    </FormField>
                                <!-- Special Price -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.special-price') }}
    </FormLabel>
                                    <FormControl type="number" name="special_price" :rules="'min_value:0|max_value:' + ticketItem.price" v-model="ticketItem.special_price" :label="$t('admin::app.catalog.products.edit.types.booking.event.special-price')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.event.special-price')" />
                                    <FormError control-name="special_price" />
    </FormField>
    </div>

                            <div class="grid grid-cols-2 gap-4">
                                <!-- Special Price From -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.valid-from') }}
    </FormLabel>
                                    <FormControl type="datetime" name="special_price_from" :rules="ticketItem.special_price_from ? 'required|after:' + $page.props.bookingDateMin : ''" v-model="ticketItem.special_price_from" :label="$t('admin::app.catalog.products.edit.types.booking.event.valid-from')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.event.valid-from')" />
                                    <FormError control-name="special_price_from" />
    </FormField>
                                <!-- Special Price To -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.products.edit.types.booking.event.valid-until') }}
    </FormLabel>
                                    <FormControl type="datetime" name="special_price_to" :rules="ticketItem.special_price_from ? 'after:' + ticketItem.special_price_from : ''" v-model="ticketItem.special_price_to" :label="$t('admin::app.catalog.products.edit.types.booking.event.valid-until')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.event.valid-until')" />
                                    <FormError control-name="special_price_to" />
    </FormField>
    </div>

                            <!-- Description -->
                            <FormField class="mb-0!">
                                <FormLabel class="required">
                                    {{ $t('admin::app.catalog.products.edit.types.booking.event.description') }}
    </FormLabel>
                                <FormControl type="textarea" name="description" rules="required" v-model="ticketItem.description" :label="$t('admin::app.catalog.products.edit.types.booking.event.description')" :placeholder="$t('admin::app.catalog.products.edit.types.booking.event.description')" rows="9" />
                                <FormError control-name="description" />
    </FormField>
    </template>

                    </Drawer>
    </form>
            </AdminForm>
</template>
