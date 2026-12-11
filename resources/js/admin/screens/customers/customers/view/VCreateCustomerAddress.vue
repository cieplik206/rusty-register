<!-- `v-create-customer-address`, ported from resources/views/admin/customers/customers/view.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateCustomerAddress',
    emits: ['address-created'],

    data() {
        return {
            country: "",

            state: "",

            countryStates: ($core.groupedStatesByCountries()),

            isLoading: false,
        };
    },

    methods: {
        create(params, { resetForm, setErrors }) {
            this.isLoading = true;

            params.default_address = params.default_address ?? 0;

            this.$axios.post(`${$route('admin.customers.customers.addresses.store', $props().customer?.id)}`, params)
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$emit('address-created', response.data.data);

                    resetForm();

                    this.isLoading = false;

                    this.$refs.createAddress.toggle();
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        haveStates() {
            /*
            * The double negation operator is used to convert the value to a boolean.
            * It ensures that the final result is a boolean value,
            * true if the array has a length greater than 0, and otherwise false.
            */
            return !!this.countryStates[this.country]?.length;
        },
    },
})
</script>

<template>
            <!-- Address Create Button -->
            <template v-if="$can('customers.addresses.create')">
    <div
                    class="flex cursor-pointer items-center justify-between gap-1.5 px-2.5 text-blue-600 transition-all hover:underline"
                    @click="$refs.createAddress.toggle()"
                >
                    {{ $t('admin::app.customers.customers.view.address.create.create-btn') }}
    </div>
            </template>

            <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                <form @submit="handleSubmit($event, create)">

                    <!-- Address Create Drawer -->
                    <Drawer width="350px" ref="createAddress" :slot-attrs="{ 'header': { 'class': 'py-5' } }"><template #header>
                            <p class="text-lg font-bold text-gray-800 dark:text-white">
                                {{ $t('admin::app.customers.customers.view.address.create.title') }}
    </p>
                        </template><template #content>

                            <!-- Company Name -->
                            <FormField class="w-full">
                                <FormLabel>
                                    {{ $t('admin::app.customers.customers.view.address.create.company-name') }}
    </FormLabel>
                                <FormControl type="hidden" name="customer_id" :value="$page.props.customer?.id" />
                                <FormControl type="text" name="company_name" :label="$t('admin::app.customers.customers.view.address.create.company-name')" :placeholder="$t('admin::app.customers.customers.view.address.create.company-name')" />
                                <FormError control-name="company_name" />
    </FormField>
                            <!-- Vat Id -->
                            <FormField class="w-full">
                                <FormLabel>
                                    {{ $t('admin::app.customers.customers.view.address.create.vat-id') }}
    </FormLabel>
                                <FormControl type="text" name="vat_id" :label="$t('admin::app.customers.customers.view.address.create.vat-id')" :placeholder="$t('admin::app.customers.customers.view.address.create.vat-id')" />
                                <FormError control-name="vat_id" />
    </FormField>
                            <!-- First Name -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.first-name') }}
    </FormLabel>
                                <FormControl type="text" name="first_name" rules="required" :label="$t('admin::app.customers.customers.view.address.create.first-name')" :placeholder="$t('admin::app.customers.customers.view.address.create.first-name')" />
                                <FormError control-name="first_name" />
    </FormField>
                            <!-- Last Name -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.last-name') }}
    </FormLabel>
                                <FormControl type="text" name="last_name" rules="required" :label="$t('admin::app.customers.customers.view.address.create.last-name')" :placeholder="$t('admin::app.customers.customers.view.address.create.last-name')" />
                                <FormError control-name="last_name" />
    </FormField>
                            <!-- E-mail -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.email') }}
    </FormLabel>
                                <FormControl type="text" name="email" rules="required|email" :label="$t('admin::app.customers.customers.view.address.create.email')" :placeholder="$t('admin::app.customers.customers.view.address.create.email')" />
                                <FormError control-name="email" />
    </FormField>
                            <!--Phone number -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.phone') }}
    </FormLabel>
                                <FormControl type="text" name="phone" rules="required|phone" :label="$t('admin::app.customers.customers.view.address.create.phone')" :placeholder="$t('admin::app.customers.customers.view.address.create.phone')" />
                                <FormError control-name="phone" />
    </FormField>
                            <!-- Street Address -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.street-address') }}
    </FormLabel>
                                <FormControl type="text" id="address[0]" name="address[0]" class="mb-2" rules="required" :label="$t('admin::app.customers.customers.view.address.create.street-address')" :placeholder="$t('admin::app.customers.customers.view.address.create.street-address')" />
                                <FormError class="mb-2" control-name="address[0]" />
                                <FormError control-name="address[]" />
                                <template v-if="$core.getConfigData('customer.address.information.street_lines') > 1">
    <template v-for="(i, idx1) in $iter($range(1, $core.getConfigData('customer.address.information.street_lines')))" :key="idx1">
    <FormControl type="text" :id="$cat('address[', i, ']')" :name="$cat('address[', i, ']')" :label="$t('admin::app.customers.customers.view.address.create.street-address')" :placeholder="$t('admin::app.customers.customers.view.address.create.street-address')" />
                                        <FormError :control-name="$cat('address[', i, ']')" />
    </template>
    </template>
    </FormField>
                            <!-- City -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.city') }}
    </FormLabel>
                                <FormControl type="text" name="city" rules="required" :label="$t('admin::app.customers.customers.view.address.create.city')" :placeholder="$t('admin::app.customers.customers.view.address.create.city')" />
                                <FormError control-name="city" />
    </FormField>
                            <!-- PostCode -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.post-code') }}
    </FormLabel>
                                <FormControl type="text" name="postcode" rules="required|postcode" :label="$t('admin::app.customers.customers.view.address.create.post-code')" :placeholder="$t('admin::app.customers.customers.view.address.create.post-code')" />
                                <FormError control-name="postcode" />
    </FormField>
                            <!-- Country Name -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.country') }}
    </FormLabel>
                                <FormControl type="select" name="country" rules="required" v-model="country" :label="$t('admin::app.customers.customers.view.address.create.country')" @change="state = ''">
                                    <template v-for="(country, idx1) in $values($core.countries())" :key="idx1">
    <option :value="country?.code">{{ country?.name }}</option>
                                    </template>
    </FormControl>
                                <FormError control-name="country" />
    </FormField>
                            <!-- State Name -->
                            <FormField class="w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.address.create.state') }}
    </FormLabel>
                                <template v-if="haveStates()">
                                    <FormControl type="select" id="state" name="state" rules="required" v-model="state" :label="$t('admin::app.customers.customers.view.address.create.state')" :placeholder="$t('admin::app.customers.customers.view.address.create.state')">
                                        <option
                                            v-for='(state, index) in countryStates[country]'
                                            :value="state.code"
                                        >
                                            {{ state.default_name }}
                                        </option>
                                    </FormControl>
    </template>

                                <template v-else>
                                    <FormControl type="text" name="state" v-model="state" rules="required" :label="$t('admin::app.customers.customers.view.address.create.state')" :placeholder="$t('admin::app.customers.customers.view.address.create.state')" />
    </template>

                                <FormError control-name="state" />
    </FormField>
                            <!-- Default Address -->
                            <FormField class="flex items-center gap-2.5">
                                <FormControl type="checkbox" id="default_address" name="default_address" :value="1" for="default_address" :label="$t('admin::app.customers.customers.view.address.create.default-address')" :checked="false" />
                                <label
                                    class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                    for="default_address"
                                >
                                    {{ $t('admin::app.customers.customers.view.address.create.default-address') }}
    </label>
                            </FormField>
                            <FormError control-name="default_address" />

                            <!-- Modal Submission -->
                            <Button button-type="submit" class="primary-button w-full max-w-full justify-center" :title="$t('admin::app.customers.customers.view.address.create.save-btn-title')" :loading="isLoading" :disabled="isLoading" />
    </template>
                        <!-- Drawer Header -->

                        <!-- Drawer Content -->

                    </Drawer>

                </form>
            </AdminForm>
</template>
