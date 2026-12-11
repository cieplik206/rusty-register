<!-- `v-edit-customer-address`, ported from resources/views/admin/customers/customers/view.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VEditCustomerAddress',
    props: ['address'],

    emits: ['address-updated'],

    data() {
        return {
            countryStates: ($core.groupedStatesByCountries()),

            isLoading: false,
        };
    },

    methods: {
        update(params, { resetForm, setErrors }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.createOrUpdateForm);

            formData.append('_method', 'put');

            formData.append('default_address', formData.get('default_address') ? 1 : 0);

            this.$axios.post(`${$route('admin.customers.customers.addresses.update', ':id')}`.replace(':id', params?.address_id), formData)
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$emit('address-updated', response.data.data);

                    this.isLoading = false;

                    this.$refs.customerAddressModal.toggle();
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        haveStates() {
            return !!this.countryStates[this.address.country]?.length;
        }
    }
})
</script>

<template>
            <div>
                <!-- Address Edit Button -->
                <template v-if="$can('customers.addresses.edit')">
    <p
                        class="cursor-pointer text-blue-600 transition-all hover:underline"
                        @click="$refs.customerAddressModal.toggle()"
                    >
                        {{ $t('admin::app.customers.customers.view.address.edit.edit-btn') }}
    </p>
                </template>

                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">

                    <form
                        @submit="handleSubmit($event, update)"
                        ref="createOrUpdateForm"
                    >
                        <!-- Address Edit Drawer -->
                        <Drawer width="350px" ref="customerAddressModal" :slot-attrs="{ 'header': { 'class': 'py-5' } }"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.customers.customers.view.address.edit.title') }}
    </p>
                            </template><template #content>

                                <!-- Company Name -->
                                <FormField class="w-full">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.view.address.edit.company-name') }}
    </FormLabel>
                                    <FormControl type="hidden" name="customer_id" :value="address.customer_id" />
                                    <FormControl type="hidden" name="address_id" :value="address.id" />
                                    <FormControl type="text" name="company_name" :value="address.company_name" :label="$t('admin::app.customers.customers.view.address.edit.company-name')" :placeholder="$t('admin::app.customers.customers.view.address.edit.company-name')" />
                                    <FormError control-name="company_name" />
    </FormField>
                                <!-- Vat Id -->
                                <FormField class="w-full">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.view.address.edit.vat-id') }}
    </FormLabel>
                                    <FormControl type="text" name="vat_id" :value="address.vat_id" :label="$t('admin::app.customers.customers.view.address.edit.vat-id')" :placeholder="$t('admin::app.customers.customers.view.address.edit.vat-id')" />
                                    <FormError control-name="vat_id" />
    </FormField>
                                <!-- First Name -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.first-name') }}
    </FormLabel>
                                    <FormControl type="text" name="first_name" :value="address.first_name" rules="required" :label="$t('admin::app.customers.customers.view.address.edit.first-name')" :placeholder="$t('admin::app.customers.customers.view.address.edit.first-name')" />
                                    <FormError control-name="first_name" />
    </FormField>
                                <!-- Last Name -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.last-name') }}
    </FormLabel>
                                    <FormControl type="text" name="last_name" :value="address.last_name" rules="required" :label="$t('admin::app.customers.customers.view.address.edit.last-name')" :placeholder="$t('admin::app.customers.customers.view.address.edit.last-name')" />
                                    <FormError control-name="last_name" />
    </FormField>
                                <!-- E-mail -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.email') }}
    </FormLabel>
                                    <FormControl type="text" name="email" :value="address.email" rules="required|email" :label="$t('admin::app.customers.customers.view.address.edit.email')" :placeholder="$t('admin::app.customers.customers.view.address.edit.email')" />
                                    <FormError control-name="email" />
    </FormField>
                                <!--Phone number -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.phone') }}
    </FormLabel>
                                    <FormControl type="text" name="phone" :value="address.phone" rules="required|phone" :label="$t('admin::app.customers.customers.view.address.edit.phone')" :placeholder="$t('admin::app.customers.customers.view.address.edit.phone')" />
                                    <FormError control-name="phone" />
    </FormField>
                                <!-- Street Address -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.street-address') }}
    </FormLabel>
                                    <FormControl type="text" id="address[0]" name="address[0]" :value="address.address.split('\n')[0]" rules="required" :label="$t('admin::app.customers.customers.view.address.edit.street-address')" :placeholder="$t('admin::app.customers.customers.view.address.edit.street-address')" />
                                    <FormError class="mb-2" control-name="address[0]" />
    </FormField>
                                <FormField>
                                    <template v-if="$core.getConfigData('customer.address.information.street_lines') > 1">
    <template v-for="(i, idx1) in $iter($range(1, $core.getConfigData('customer.address.information.street_lines')))" :key="idx1">
    <FormControl type="text" :id="$cat('address[', i, ']')" :name="$cat('address[', i, ']')" :value="($cat('address.address.split(\'\\n\')[', i, ']'))" :label="$t('admin::app.customers.customers.view.address.edit.street-address')" :placeholder="$t('admin::app.customers.customers.view.address.edit.street-address')" />
                                            <FormError :control-name="$cat('address[', i, ']')" />
    </template>
    </template>
    </FormField>
                                <!-- City -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.city') }}
    </FormLabel>
                                    <FormControl type="text" name="city" :value="address.city" rules="required" :label="$t('admin::app.customers.customers.view.address.edit.city')" :placeholder="$t('admin::app.customers.customers.view.address.edit.city')" />
                                    <FormError control-name="city" />
    </FormField>
                                <!-- PostCode -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.post-code') }}
    </FormLabel>
                                    <FormControl type="text" name="postcode" :value="address.postcode" rules="required|postcode" :label="$t('admin::app.customers.customers.view.address.edit.post-code')" :placeholder="$t('admin::app.customers.customers.view.address.edit.post-code')" />
                                    <FormError control-name="postcode" />
    </FormField>
                                <!-- Country Name -->
                                <FormField class="w-full">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.view.address.edit.country') }}
    </FormLabel>
                                    <FormControl type="select" name="country" rules="required" :label="$t('admin::app.customers.customers.view.address.edit.country')" v-model="address.country" @change="address.state = ''">
                                        <template v-for="(country, idx1) in $values($core.countries())" :key="idx1">
    <option
                                                v-bind="$attrString((country?.code == $config('app.default_country') ? 'selected' : ''))"
                                                :value="country?.code"
                                            >
                                                {{ country?.name }}
                                            </option>
                                        </template>
    </FormControl>
                                    <FormError control-name="country" />
    </FormField>
                                <!-- State Name -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.address.edit.state') }}
    </FormLabel>
                                    <template v-if="haveStates()">
                                        <FormControl type="select" id="state" name="state" rules="required" :label="$t('admin::app.customers.customers.view.address.edit.state')" :placeholder="$t('admin::app.customers.customers.view.address.edit.state')" v-model="address.state">
                                            <option
                                                v-for='(state, index) in countryStates[address.country]'
                                                :value="state.code"
                                            >
                                                {{ state.default_name }}
                                            </option>
                                        </FormControl>
    </template>

                                    <template v-else>
                                        <FormControl type="text" name="state" :value="address.state" v-model="address.state" rules="required" :label="$t('admin::app.customers.customers.view.address.edit.state')" :placeholder="$t('admin::app.customers.customers.view.address.edit.state')" />
    </template>

                                    <FormError control-name="state" />
    </FormField>
                                <!-- Default Address -->
                                <FormField class="flex items-center gap-2.5">
                                    <FormControl type="checkbox" id="default_address" name="default_address" :value="1" for="default_address" :label="$t('admin::app.customers.customers.view.address.edit.default-address')" :checked="address.default_address" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="default_address"
                                    >
                                        {{ $t('admin::app.customers.customers.view.address.edit.default-address') }}
    </label>
                                </FormField>
                                <FormError control-name="default_address" />

                                <!-- Modal Submission -->
                                <Button button-type="submit" class="primary-button w-full max-w-full justify-center" :title="$t('admin::app.customers.customers.view.address.edit.save-btn-title')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Drawer Content -->

                        </Drawer>
    </form>

                </AdminForm>

            </div>
</template>
