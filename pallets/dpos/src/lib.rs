#![cfg_attr(not(feature = "std"), no_std)]

pub use pallet::*;

#[cfg(test)]
mod mock;

#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/polkadot_sdk/frame_runtime/index.html
// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html
// https://paritytech.github.io/polkadot-sdk/master/frame_support/attr.pallet.html#dev-mode-palletdev_mode
#[frame_support::pallet(dev_mode)]
pub mod pallet {
	use frame::traits::AtLeast32BitUnsigned;
	use frame_benchmarking::account;
	use frame_support::{
		pallet_prelude::*,
		traits::{fungible::{self, hold::Mutate}, FindAuthor},
	};
	use frame_support::traits::tokens::Balance;
	use frame_system::pallet_prelude::*;
	use sp_runtime::generic::BlockId::Number;
	use sp_runtime::traits::BlockNumber;
	use sp_runtime::TransactionalError;
	use sp_std::prelude::*;
	use crate::mock::MaxValidators;
	use crate::mock::RuntimeCall::Balances;

	pub trait ReportNewValidatorSet<AccountId> {
		fn report_new_validator_set(_new_set: Vec<AccountId>);
	}

	pub type BalanceOf<T> = <<T as Config>::NativeBalance as fungible::Inspect<
		<T as frame_system::Config>::AccountId,
	>>::Balance;

	#[pallet::pallet]
	pub struct Pallet<T>(_);

	/// Configure the pallet by specifying the parameters and types on which it depends.
	#[pallet::config]
	pub trait Config: frame_system::Config {
		/// Because this pallet emits events, it depends on the runtime's definition of an event.
		/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/reference_docs/frame_runtime_types/index.html
		type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;

		/// Type to access the Balances Pallet.
		type NativeBalance: fungible::Inspect<Self::AccountId>
			+ fungible::Mutate<Self::AccountId>
			+ fungible::hold::Inspect<Self::AccountId>
			+ fungible::hold::Mutate<Self::AccountId, Reason = Self::RuntimeHoldReason>
			+ fungible::freeze::Inspect<Self::AccountId>
			+ fungible::freeze::Mutate<Self::AccountId>;

		/// The maximum number of authorities that the pallet can hold.
		type MaxValidators: Get<u32>;

		type MaxActiveValidators: Get<u32>;

		type MaxDelegators: Get<u32>;

		/// The number of blocks to get new validators in.
		type ValidatorRefreshBlockCount: Get<u8>;

		/// Find the author of a block. A fake provide for this type is provided in the runtime. You
		/// can use a similar mechanism in your tests.
		type FindAuthor: FindAuthor<Self::AccountId>;

		/// Report the new validators to the runtime. This is done through a custom trait defined in
		/// this pallet.
		type ReportNewValidatorSet: ReportNewValidatorSet<Self::AccountId>;

		/// Overarching hold reason.
		type RuntimeHoldReason: From<HoldReason>;

		type VoteCount: Parameter + Member + CheckedSub + CheckedAdd + AtLeast32BitUnsigned; // TODO make this more?

		type StakeAmount: Parameter + Member + CheckedSub + CheckedAdd + AtLeast32BitUnsigned + Zero + Into<BalanceOf<Self>>; // make this more than u32?
	}

	/// A reason for the pallet placing a hold on funds.
	#[pallet::composite_enum]
	pub enum HoldReason {
		/// Funds are held in the pallet.
		#[codec(index = 0)]
		DposHold,
	}

	/// The pallet's storage items.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#storage
	/// https://paritytech.github.io/polkadot-sdk/master/frame_support/pallet_macros/attr.storage.html
	#[pallet::storage]
	pub type Something<T> = StorageValue<Value = u32>; // TODO bN?
	#[pallet::storage]
	pub type ValidatorsRegistered<T: Config> = StorageMap<Key = T::AccountId, Value = ()>;

	#[pallet::storage]
	pub type ActiveValidators<T: Config> = StorageMap<Key = T::AccountId, Value = ()>;

	#[pallet::storage]
	pub type DelegatorsRegistered<T: Config> = StorageMap<Key = T::AccountId, Value = T::StakeAmount>;

	#[pallet::storage]
	pub type ValidatorsToStake<T: Config> = StorageMap<Key = T::AccountId, Value = T::StakeAmount>;


	/// Pallets use events to inform users when important changes are made.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#event-and-error
	#[pallet::event]
	#[pallet::generate_deposit(pub(super) fn deposit_event)]
	pub enum Event<T: Config> {
		/// We usually use passive tense for events.
		SomethingStored { something: u32, who: T::AccountId },
	}

	/// Errors inform users that something went wrong.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#event-and-error
	#[pallet::error]
	pub enum Error<T> {
		TooManyValidators,
	}

	/// Dispatchable functions allows users to interact with the pallet and invoke state changes.
	/// These functions materialize as "extrinsics", which are often compared to transactions.
	/// Dispatchable functions must be annotated with a weight and must return a DispatchResult.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#dispatchables
	#[pallet::call]
	impl<T: Config> Pallet<T> {
		/// An example of directly updating the authorities into [`Config::ReportNewValidatorSet`].
		#[pallet::weight(10_000)]
		pub fn force_report_new_validators(
			origin: OriginFor<T>,
			new_set: Vec<T::AccountId>,
		) -> DispatchResult {
			ensure_root(origin)?;
			ensure!(
				(new_set.len() as u32) < T::MaxValidators::get(),
				Error::<T>::TooManyValidators
			);
			T::ReportNewValidatorSet::report_new_validator_set(new_set);
			Ok(())
		}

		pub fn register_validator(origin: OriginFor<T>) -> DispatchResult {
			// 1. verify origin as signed
			let account = ensure_signed(origin)?;
			if !<ValidatorsRegistered<T>>::contains_key(account.clone()) {
				<ValidatorsRegistered<T>>::insert(&account, ());
			} else {
				return Err(DispatchError::Transactional(TransactionalError::LimitReached)) // TODO right error?
			}

			Ok(())
		}

		pub fn register_delegator(origin: OriginFor<T>, stake: T::StakeAmount) -> DispatchResult {
			// 1. verify origin as signed
			let account = ensure_signed(origin)?;
			if !<DelegatorsRegistered<T>>::contains_key(account.clone()) {
				T::NativeBalance::hold(&HoldReason::DposHold.into(), &account, stake.clone().into())?;
				<DelegatorsRegistered<T>>::insert(&account, stake); // TODO fix
			} else {
				return Err(DispatchError::Transactional(TransactionalError::LimitReached)) // TODO right error?
			}

			Ok(())
		}

		pub fn vote(origin: OriginFor<T>, validator: T::AccountId) -> DispatchResult {
			let account = ensure_signed(origin)?;

			// make sure that delegator exist & make sure that validator exists
			if let Some(votes) = <DelegatorsRegistered<T>>::get(account.clone()) {
				if <ValidatorsRegistered<T>>::contains_key(validator.clone()) {
					<ValidatorsToStake<T>>::mutate(validator, |b| *b = Some(b.clone().unwrap_or(T::StakeAmount::zero()) + votes));
				} else {
					// errors
				}
			} else {
				return Err(DispatchError::Transactional(TransactionalError::LimitReached)) // TODO right error?
			}

			Ok(())
		}
	}

	impl<T: Config> Pallet<T> {
		// A function to get you an account id for the current block author.
		pub fn find_author() -> Option<T::AccountId> {
			// If you want to see a realistic example of the `FindAuthor` interface, see
			// `pallet-authorship`.
			T::FindAuthor::find_author::<'_, Vec<_>>(Default::default())
		}
	}

	#[pallet::hooks]
	impl<T: Config> Hooks<BlockNumberFor<T>> for Pallet<T> {
		fn on_initialize(bn: BlockNumberFor<T>) -> Weight {
			// set new valid validators


			// what do we assume
			let refresh_interval: u8 = T::ValidatorRefreshBlockCount::get();
			let max_active_validators = T::MaxActiveValidators::get();
			let max_validators = T::MaxValidators::get();

			if bn % refresh_interval.into() == BlockNumberFor::<T>::zero() {
				ActiveValidators::<T>::clear(max_active_validators, None);
				ValidatorsToStake::<T>::clear(max_validators, None);
			}
		}
	}

}

