<!-- `v-checkout-address-form`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCheckoutAddressForm',
    props: {
        controlName: {
            type: String,
            required: true,
        },

        address: {
            type: Object,

            default: () => ({
                id: 0,
                company_name: '',
                first_name: '',
                last_name: '',
                email: '',
                address: [],
                country: '',
                state: '',
                city: '',
                postcode: '',
                phone: '',
            }),
        },
    },

    data() {
        return {
            selectedCountry: this.address.country,

            selectedState: this.address.state,

            countries: [],

            states: null,
        }
    },

    created() {
        this.getCountries();

        this.getStates();
    },

    computed: {
        haveStates() {
            return !! this.states[this.selectedCountry]?.length;
        },
    },

    methods: {
        getCountries() {
            this.$axios.get(`${$route('shop.api.core.countries')}`)
                .then(response => {
                    this.countries = response.data.data;
                })
                .catch(() => {});
        },

        getStates() {
            this.$axios.get(`${$route('shop.api.core.states')}`)
                .then(response => {
                    this.states = response.data.data;
                })
                .catch(() => {});
        },
    }
})
</script>

<template>
            <div class="mt-2">
                <FormField class="hidden">
                    <FormControl type="text" :name="controlName + '.id'" :value="address.id" />
    </FormField>
                <!-- Company Name -->
                <FormField>
                    <FormLabel>
                        {{ $t('admin::app.sales.orders.create.cart.address.company-name') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.company_name'" :value="address.company_name" :placeholder="$t('admin::app.sales.orders.create.cart.address.company-name')" />
    </FormField>

                <!-- VatId Name -->
                <FormField>
                    <FormLabel>
                        {{ $t('admin::app.sales.orders.create.cart.address.vat-id') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.vat_id'" :value="address.vat_id" :label="$t('admin::app.sales.orders.create.cart.address.vat-id')" :placeholder="$t('admin::app.sales.orders.create.cart.address.vat-id')" />
                    <FormError :name="controlName + '.vat_id'" />
    </FormField>

                <!-- First Name -->
                <FormField>
                    <FormLabel class="required mt-0!">
                        {{ $t('admin::app.sales.orders.create.cart.address.first-name') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.first_name'" :value="address.first_name" rules="required" :label="$t('admin::app.sales.orders.create.cart.address.first-name')" :placeholder="$t('admin::app.sales.orders.create.cart.address.first-name')" />
                    <FormError :name="controlName + '.first_name'" />
    </FormField>

                <!-- Last Name -->
                <FormField>
                    <FormLabel class="required mt-0!">
                        {{ $t('admin::app.sales.orders.create.cart.address.last-name') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.last_name'" :value="address.last_name" rules="required" :label="$t('admin::app.sales.orders.create.cart.address.last-name')" :placeholder="$t('admin::app.sales.orders.create.cart.address.last-name')" />
                    <FormError :name="controlName + '.last_name'" />
    </FormField>

                <!-- Email -->
                <FormField>
                    <FormLabel class="required mt-0!">
                        {{ $t('admin::app.sales.orders.create.cart.address.email') }}
    </FormLabel>
                    <FormControl type="email" :name="controlName + '.email'" :value="address.email" rules="required|email" :label="$t('admin::app.sales.orders.create.cart.address.email')" placeholder="email@example.com" />
                    <FormError :name="controlName + '.email'" />
    </FormField>

                <!-- Street Address -->
                <FormField>
                    <FormLabel class="required mt-0!">
                        {{ $t('admin::app.sales.orders.create.cart.address.street-address') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.address.[0]'" :value="address.address[0]" rules="required|address" :label="$t('admin::app.sales.orders.create.cart.address.street-address')" :placeholder="$t('admin::app.sales.orders.create.cart.address.street-address')" />
                    <FormError class="mb-2" :name="controlName + '.address.[0]'" />
                    <template v-if="$core.getConfigData('customer.address.information.street_lines') > 1">
    <template v-for="(i, idx1) in $iter($range(1, $core.getConfigData('customer.address.information.street_lines')))" :key="idx1">
    <FormControl type="text" :name="($cat('controlName + \'.address.[', i, ']\''))" class="mt-2" rules="address" :label="$t('admin::app.sales.orders.create.cart.address.street-address')" :placeholder="$t('admin::app.sales.orders.create.cart.address.street-address')" />
                            <FormError class="mb-2" :name="($cat('controlName + \'.address.[', i, ']\''))" />
    </template>
    </template>
    </FormField>

                <!-- Country -->
                <FormField class="mb-4!">
                    <FormLabel :class="$cat(($truthy($core.isCountryRequired()) ? 'required' : ''), ' mt-0!')">
                        {{ $t('admin::app.sales.orders.create.cart.address.country') }}
    </FormLabel>
                    <FormControl type="select" :name="controlName + '.country'" :value="address.country" v-model="selectedCountry" :rules="($truthy($core.isCountryRequired()) ? 'required' : '')" :label="$t('admin::app.sales.orders.create.cart.address.country')" :placeholder="$t('admin::app.sales.orders.create.cart.address.country')" @change="selectedState = ''">
                        <option value="">
                            {{ $t('admin::app.sales.orders.create.cart.address.select-country') }}
    </option>

                        <option
                            v-for="country in countries"
                            :value="country.code"
                        >
                            {{ country.name }}
                        </option>
                    </FormControl>
                    <FormError :name="controlName + '.country'" />
    </FormField>

                <!-- State -->
                <FormField>
                    <FormLabel :class="$cat(($truthy($core.isStateRequired()) ? 'required' : ''), ' mt-0!')">
                        {{ $t('admin::app.sales.orders.create.cart.address.state') }}
    </FormLabel>
                    <template v-if="states">
                        <template v-if="haveStates">
                            <FormControl type="select" :name="controlName + '.state'" :value="address.state" v-model="selectedState" :rules="($truthy($core.isStateRequired()) ? 'required' : '')" :label="$t('admin::app.sales.orders.create.cart.address.state')" :placeholder="$t('admin::app.sales.orders.create.cart.address.state')">
                                <option value="">
                                    {{ $t('admin::app.sales.orders.create.cart.address.select-state') }}
    </option>

                                <option
                                    v-for='state in states[selectedCountry]'
                                    :value="state.code"
                                >
                                    {{ state.default_name }}
                                </option>
                            </FormControl>
    </template>

                        <template v-else>
                            <FormControl type="text" :name="controlName + '.state'" :value="address.state" v-model="selectedState" :rules="($truthy($core.isStateRequired()) ? 'required' : '')" :label="$t('admin::app.sales.orders.create.cart.address.state')" :placeholder="$t('admin::app.sales.orders.create.cart.address.state')" />
    </template>
                    </template>

                    <FormError :name="controlName + '.state'" />
    </FormField>

                <!-- City -->
                <FormField>
                    <FormLabel class="required mt-0!">
                        {{ $t('admin::app.sales.orders.create.cart.address.city') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.city'" :value="address.city" rules="required" :label="$t('admin::app.sales.orders.create.cart.address.city')" :placeholder="$t('admin::app.sales.orders.create.cart.address.city')" />
                    <FormError :name="controlName + '.city'" />
    </FormField>

                <!-- Postcode -->
                <FormField>
                    <FormLabel :class="$cat(($truthy($core.isPostCodeRequired()) ? 'required' : ''), ' mt-0!')">
                        {{ $t('admin::app.sales.orders.create.cart.address.postcode') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.postcode'" :value="address.postcode" :rules="$cat(($truthy($core.isPostCodeRequired()) ? 'required' : ''), '|postcode')" :label="$t('admin::app.sales.orders.create.cart.address.postcode')" :placeholder="$t('admin::app.sales.orders.create.cart.address.postcode')" />
                    <FormError :name="controlName + '.postcode'" />
    </FormField>

                <!-- Phone Number -->
                <FormField>
                    <FormLabel class="required mt-0!">
                        {{ $t('admin::app.sales.orders.create.cart.address.phone') }}
    </FormLabel>
                    <FormControl type="text" :name="controlName + '.phone'" :value="address.phone" rules="required|numeric" :label="$t('admin::app.sales.orders.create.cart.address.phone')" :placeholder="$t('admin::app.sales.orders.create.cart.address.phone')" />
                    <FormError :name="controlName + '.phone'" />
    </FormField>

            </div>
</template>
